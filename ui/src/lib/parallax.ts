/**
 * Pointer (and optional scroll) parallax for poster scenes.
 *
 *   <section use:parallax={{ strength: 24, scroll: true }}>
 *     <h1 data-depth="-0.2">IRIS</h1>      <!-- negative: moves against the pointer -->
 *     <img data-depth="0.4" ... />        <!-- positive: follows the pointer -->
 *   </section>
 *
 * One rAF loop per scene, lerp-smoothed, only running while something is still moving.
 * Writes `transform: translate3d()` on each `[data-depth]` descendant and `--px`/`--py`
 * (smoothed pointer, -1..1) on the scene. Reads layout only on resize, never per frame.
 * Off entirely (no listeners doing work, no rAF, transforms cleared) under reduced motion.
 * Coarse pointers (touch) get a slow idle drift instead of pointer tracking.
 */
import { ui } from './stores/ui.svelte';

export interface ParallaxOptions {
  /** Max offset in px for depth 1 at the scene edge. Default 18. */
  strength?: number;
  /** Also shift layers by the nearest scrollable ancestor's scroll offset. Default false. */
  scroll?: boolean;
}

/** Offset in px for a layer at `depth`, pointer at normalised `nx`,`ny` (-1..1). */
export function depthOffset(depth: number, nx: number, ny: number, strength: number): { x: number; y: number } {
  const cx = Math.max(-1, Math.min(1, nx));
  const cy = Math.max(-1, Math.min(1, ny));
  return { x: cx * depth * strength + 0, y: cy * depth * strength + 0 };
}

/** Exponential smoothing step: moves `current` a fraction `t` of the way to `target`. */
export function lerp(current: number, target: number, t: number): number {
  return current + (target - current) * t;
}

const SCROLL_FACTOR = 0.12;
const SMOOTH = 0.09;
const EPS = 0.0005;

function scrollParent(node: HTMLElement): HTMLElement | null {
  let el: HTMLElement | null = node;
  while (el && el !== document.body) {
    const oy = getComputedStyle(el).overflowY;
    if ((oy === 'auto' || oy === 'scroll') && el.scrollHeight > el.clientHeight) return el;
    el = el.parentElement;
  }
  return null;
}

/** Off under reduced motion or when Settings > Appearance > Parallax is off. */
function motionReduced(): boolean {
  const root = document.documentElement.dataset;
  return ui.reducedMotion || !ui.parallax || root.motion === 'reduced' || root.parallax === 'off';
}

export function parallax(node: HTMLElement, opts: ParallaxOptions = {}) {
  let strength = opts.strength ?? 18;
  let useScroll = opts.scroll ?? false;
  const coarse = matchMedia('(pointer: coarse)');

  let layers: { el: HTMLElement; depth: number }[] = [];
  let rect = node.getBoundingClientRect();
  let scroller: HTMLElement | null = null;
  let scrollY = 0;
  let tx = 0, ty = 0, cx = 0, cy = 0;
  let sy = 0;
  let raf = 0;
  let idleStart = 0;

  const collect = () => {
    layers = [...node.querySelectorAll<HTMLElement>('[data-depth]')].map((el) => ({
      el,
      depth: Number.parseFloat(el.dataset.depth ?? '0') || 0,
    }));
  };

  const clear = () => {
    cancelAnimationFrame(raf);
    raf = 0;
    tx = ty = cx = cy = sy = 0;
    for (const l of layers) l.el.style.transform = '';
    node.style.removeProperty('--px');
    node.style.removeProperty('--py');
  };

  const write = () => {
    node.style.setProperty('--px', cx.toFixed(4));
    node.style.setProperty('--py', cy.toFixed(4));
    for (const { el, depth } of layers) {
      const o = depthOffset(depth, cx, cy, strength);
      const y = o.y - sy * depth * SCROLL_FACTOR;
      el.style.transform = `translate3d(${o.x.toFixed(2)}px, ${y.toFixed(2)}px, 0)`;
    }
  };

  const idle = () => coarse.matches;

  const frame = (now: number) => {
    raf = 0;
    if (motionReduced()) return clear();
    if (idle()) {
      if (!idleStart) idleStart = now;
      const t = (now - idleStart) / 1000;
      tx = Math.sin(t * 0.25) * 0.6;
      ty = Math.cos(t * 0.19) * 0.4;
    }
    const tsy = useScroll ? scrollY : 0;
    cx = lerp(cx, tx, SMOOTH);
    cy = lerp(cy, ty, SMOOTH);
    sy = lerp(sy, tsy, 0.2);
    write();
    const moving = Math.abs(cx - tx) > EPS || Math.abs(cy - ty) > EPS || Math.abs(sy - tsy) > 0.05;
    if (moving || idle()) raf = requestAnimationFrame(frame);
  };

  const kick = () => {
    if (!raf && !motionReduced()) raf = requestAnimationFrame(frame);
  };

  const onPointer = (e: PointerEvent) => {
    if (idle() || e.pointerType === 'touch' || motionReduced()) return;
    if (rect.width === 0 || rect.height === 0) return;
    tx = ((e.clientX - rect.left) / rect.width) * 2 - 1;
    ty = ((e.clientY - rect.top) / rect.height) * 2 - 1;
    kick();
  };
  const onLeave = () => {
    tx = ty = 0;
    kick();
  };
  const onScroll = () => {
    if (!scroller) return;
    scrollY = scroller.scrollTop;
    kick();
  };

  const bindScroll = () => {
    scroller?.removeEventListener('scroll', onScroll);
    scroller = useScroll ? scrollParent(node) : null;
    scrollY = scroller?.scrollTop ?? 0;
    scroller?.addEventListener('scroll', onScroll, { passive: true });
  };

  const ro = new ResizeObserver(() => {
    rect = node.getBoundingClientRect();
    if (useScroll && !scroller) bindScroll();
  });
  ro.observe(node);
  const onWinResize = () => (rect = node.getBoundingClientRect());

  let collectQueued = false;
  const mo = new MutationObserver(() => {
    if (collectQueued) return;
    collectQueued = true;
    queueMicrotask(() => {
      collectQueued = false;
      collect();
      if (!motionReduced()) write();
    });
  });
  mo.observe(node, { childList: true, subtree: true, attributes: true, attributeFilter: ['data-depth'] });

  // ui.motion toggles flip <html data-motion>; react without polling.
  const motionMo = new MutationObserver(() => (motionReduced() ? clear() : kick()));
  motionMo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-motion', 'data-parallax'] });
  const onCoarse = () => {
    idleStart = 0;
    tx = ty = 0;
    kick();
  };
  coarse.addEventListener('change', onCoarse);

  collect();
  bindScroll();
  window.addEventListener('pointermove', onPointer, { passive: true });
  document.documentElement.addEventListener('pointerleave', onLeave, { passive: true });
  window.addEventListener('resize', onWinResize, { passive: true });
  if (idle()) kick();

  return {
    update(next: ParallaxOptions = {}) {
      strength = next.strength ?? 18;
      const s = next.scroll ?? false;
      if (s !== useScroll) {
        useScroll = s;
        bindScroll();
      }
      kick();
    },
    destroy() {
      cancelAnimationFrame(raf);
      window.removeEventListener('pointermove', onPointer);
      document.documentElement.removeEventListener('pointerleave', onLeave);
      window.removeEventListener('resize', onWinResize);
      scroller?.removeEventListener('scroll', onScroll);
      coarse.removeEventListener('change', onCoarse);
      ro.disconnect();
      mo.disconnect();
      motionMo.disconnect();
    },
  };
}
