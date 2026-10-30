<script lang="ts">
  import { player } from '../../lib/stores/player.svelte';
  import { stage } from '../../lib/stores/stage.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import { VIEW } from '../../lib/turntable-geometry';
  import type { TonearmMode } from '../../lib/turntable-math';
  import Turntable from './Turntable.svelte';

  let el: HTMLDivElement | undefined = $state();
  let box = { x: 0, y: 0, w: 0, h: 0 };
  let placed = $state(false);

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
    if (next.w < 1 || next.h < 1) return;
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
    if (!slot || !el) return;
    place(slot, true);
    const ro = new ResizeObserver(() => place(slot, false));
    ro.observe(slot);
    const onResize = () => place(slot, false);
    window.addEventListener('resize', onResize);
    return () => {
      ro.disconnect();
      window.removeEventListener('resize', onResize);
    };
  });

  const armMode: TonearmMode = $derived.by(() => {
    if (!player.track) return 'rest';
    switch (player.status) {
      case 'playing':
        return player.scrubbing ? 'cue' : 'play';
      case 'loading':
      case 'paused':
        return 'cue';
      default:
        return 'rest';
    }
  });

  const progress = $derived(player.scrubPreview !== null && player.duration > 0 ? player.scrubPreview / player.duration : player.progress());
</script>

<div class="stage" class:placed bind:this={el} aria-hidden="true">
  <Turntable
    track={player.track}
    spinning={player.status === 'playing'}
    {armMode}
    {progress}
    reducedMotion={ui.reducedMotion}
  />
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
