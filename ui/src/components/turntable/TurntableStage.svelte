<script lang="ts">
  import { player } from '../../lib/stores/player.svelte';
  import { stage } from '../../lib/stores/stage.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import { VIEW } from '../../lib/turntable-geometry';
  import type { TonearmMode } from '../../lib/turntable-math';
  import { turntableVisual } from '../../lib/player-ui';
  import Turntable from './Turntable.svelte';

  let el: HTMLDivElement | undefined = $state();
  let box = { x: 0, y: 0, w: 0, h: 0 };
  let placed = $state(false);
  let hidden = $state(false);

  const ASPECT = VIEW.w / VIEW.h;

  /** Slot box in viewport px, ignoring transforms (pages may be mid-transition). */
  function slotRect(slot: HTMLElement) {
    let x = 0;
    let y = 0;
    let node: HTMLElement | null = slot;
    while (node) {
      x += node.offsetLeft;
      y += node.offsetTop;
      node = node.offsetParent as HTMLElement | null;
    }
    const sw = slot.offsetWidth;
    const sh = slot.offsetHeight;
    // Contain the turntable's aspect ratio, centered.
    let w = sw;
    let h = sw / ASPECT;
    if (h > sh) {
      h = sh;
      w = sh * ASPECT;
    }
    return { x: x + (sw - w) / 2, y: y + (sh - h) / 2, w, h };
  }

  function same(a: typeof box, b: typeof box) {
    return Math.abs(a.x - b.x) < 0.5 && Math.abs(a.y - b.y) < 0.5 && Math.abs(a.w - b.w) < 0.5 && Math.abs(a.h - b.h) < 0.5;
  }

  function apply(next: typeof box) {
    if (!el) return;
    box = next;
    el.style.left = `${next.x}px`;
    el.style.top = `${next.y}px`;
    el.style.width = `${next.w}px`;
    el.style.height = `${next.h}px`;
  }

  /** FLIP: lay out at the new slot, then animate from the old box with transform only. */
  function place(slot: HTMLElement, animate: boolean) {
    if (!el) return;
    const next = slotRect(slot);
    // Slot collapsed (hidden on this page, or a layout with no deck): hide the stage cleanly.
    if (next.w < 1 || next.h < 1 || slot.offsetWidth < 1 || slot.offsetHeight < 1) {
      hidden = true;
      return;
    }
    hidden = false;
    if (same(next, box) && placed) return;

    if (!animate || !placed || ui.reducedMotion) {
      el.style.transition = 'opacity var(--dur-3) var(--ease-out)';
      el.style.transform = 'none';
      apply(next);
      placed = true;
      return;
    }

    const first = el.getBoundingClientRect();
    apply(next);
    const dx = first.left - next.x;
    const dy = first.top - next.y;
    const s = first.width / next.w;
    el.style.transition = 'none';
    el.style.transform = `translate(${dx}px, ${dy}px) scale(${s})`;
    void el.offsetWidth; // commit the inverted state
    el.style.transition = 'transform var(--dur-4) var(--ease-in-out), opacity var(--dur-3) var(--ease-out)';
    el.style.transform = 'none';
  }

  $effect(() => {
    const slot = stage.slots[ui.page];
    if (!slot || !el) {
      hidden = true;
      return;
    }

    // rAF-throttle: coalesce bursts of geometry notifications into one re-place per frame.
    let raf = 0;
    let wantAnimate = true;
    const schedule = (animate: boolean) => {
      wantAnimate = wantAnimate && animate;
      if (raf) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        const a = wantAnimate;
        wantAnimate = true;
        place(slot, a);
      });
    };

    // First placement animates (page change); subsequent geometry changes snap.
    place(slot, true);

    // Observe the slot itself AND its layout ancestors: a container-query flip can MOVE the
    // slot (new grid cell) without resizing it, which a slot-only observer would miss.
    const ro = new ResizeObserver(() => schedule(false));
    ro.observe(slot);
    let node = slot.parentElement;
    let climbed = 0;
    while (node && climbed < 6) {
      ro.observe(node);
      node = node.parentElement;
      climbed++;
    }

    const onResize = () => schedule(false);
    window.addEventListener('resize', onResize);

    return () => {
      if (raf) cancelAnimationFrame(raf);
      ro.disconnect();
      window.removeEventListener('resize', onResize);
    };
  });

  const hasSlot = $derived(stage.slots[ui.page] !== undefined);
  const visual = $derived(turntableVisual(player.status, player.track !== null, player.scrubbing));
  const armMode: TonearmMode = $derived(visual.armMode);
  const loading = $derived(player.loading);

  const progress = $derived(player.scrubPreview !== null && player.duration > 0 ? player.scrubPreview / player.duration : player.progress());
</script>

<!-- Shared, FLIP-positioned turntable for pages that register a TurntableSlot. -->
<div class="stage" class:placed={placed && !hidden} bind:this={el} aria-hidden="true" data-turntable-stage>
  <!-- Only drawn while a page has a slot: Now Playing draws its own turntable inside its
       parallax scene, so with no slot registered this stage stays empty (no second rAF loop). -->
  {#if hasSlot}
  <Turntable
    track={player.track}
    spinning={visual.spinning}
    dimmed={visual.dimmed}
    {loading}
    {armMode}
    {progress}
    reducedMotion={ui.reducedMotion}
  />
  {/if}
</div>

<style>
  .stage {
    position: fixed;
    left: 0;
    top: 0;
    width: 640px;
    height: 560px;
    transform-origin: 0 0;
    z-index: 1;
    pointer-events: none;
    opacity: 0;
  }
  .stage.placed {
    opacity: 1;
  }
</style>
