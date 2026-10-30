<script lang="ts">
  import { formatTime, spokenTime } from '../../lib/format';
  import { player } from '../../lib/stores/player.svelte';

  let rail: HTMLDivElement | undefined = $state();
  let hovering = $state(false);
  let dragging = $state(false);
  let hoverFrac = $state(0);

  const duration = $derived(player.duration);
  const enabled = $derived(player.track !== null && duration > 0);
  const pos = $derived(player.scrubPreview ?? player.position());
  const frac = $derived(duration > 0 ? Math.min(1, Math.max(0, pos / duration)) : 0);
  const bubbleFrac = $derived(dragging ? frac : hoverFrac);

  function fracAt(clientX: number): number {
    if (!rail) return 0;
    const r = rail.getBoundingClientRect();
    return r.width > 0 ? Math.min(1, Math.max(0, (clientX - r.left) / r.width)) : 0;
  }

  function onPointerDown(e: PointerEvent) {
    if (!enabled || e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragging = true;
    hoverFrac = fracAt(e.clientX);
    player.beginScrub(hoverFrac * duration);
    e.preventDefault();
  }

  function onPointerMove(e: PointerEvent) {
    hoverFrac = fracAt(e.clientX);
    if (dragging) player.updateScrub(hoverFrac * duration);
  }

  function onPointerUp() {
    if (!dragging) return;
    dragging = false;
    void player.endScrub(true);
  }

  function onPointerCancel() {
    if (!dragging) return;
    dragging = false;
    void player.endScrub(false);
  }

  function onKeyDown(e: KeyboardEvent) {
    if (!enabled) return;
    const now = player.position();
    const steps: Record<string, number> = {
      ArrowLeft: -5,
      ArrowDown: -5,
      ArrowRight: 5,
      ArrowUp: 5,
      PageDown: -30,
      PageUp: 30,
    };
    let target: number | null = null;
    if (e.key in steps) target = now + steps[e.key]!;
    else if (e.key === 'Home') target = 0;
    else if (e.key === 'End') target = Math.max(0, duration - 1);
    if (target === null) return;
    e.preventDefault();
    e.stopPropagation();
    void player.seek(target);
  }
</script>

<div
  class="scrubber"
  class:active={enabled && (hovering || dragging)}
  class:dragging
  class:disabled={!enabled}
  role="slider"
  tabindex={enabled ? 0 : -1}
  aria-label="Seek"
  aria-disabled={!enabled}
  aria-valuemin={0}
  aria-valuemax={Math.round(duration)}
  aria-valuenow={Math.round(pos)}
  aria-valuetext={enabled ? `${spokenTime(pos)} of ${spokenTime(duration)}` : 'Nothing playing'}
  onpointerenter={() => (hovering = true)}
  onpointerleave={() => (hovering = false)}
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onpointercancel={onPointerCancel}
  onlostpointercapture={onPointerUp}
  onkeydown={onKeyDown}
>
  <div class="rail" bind:this={rail}>
    <div class="ghost" style:transform="scaleX({hovering && !dragging ? hoverFrac : 0})"></div>
    <div class="fill" style:transform="scaleX({frac})"></div>
  </div>
  <div class="mover" style:transform="translateX({frac * 100}%)"><span class="thumb"></span></div>
  <div class="mover bubble-mover" style:transform="translateX({bubbleFrac * 100}%)">
    <span class="bubble">{formatTime(bubbleFrac * duration)}</span>
  </div>
</div>

<style>
  .scrubber {
    position: relative;
    height: 22px;
    flex: 1;
    min-width: 60px;
    cursor: pointer;
    touch-action: none;
    border-radius: var(--radius-pill);
  }
  .scrubber.disabled {
    cursor: default;
    opacity: 0.5;
  }
  .rail {
    position: absolute;
    left: 0;
    right: 0;
    top: 50%;
    height: 4px;
    margin-top: -2px;
    border-radius: var(--radius-pill);
    background: var(--line-strong);
    overflow: hidden;
    transition: transform var(--dur-2) var(--ease-out);
  }
  .active .rail {
    transform: scaleY(1.75);
  }
  .fill,
  .ghost {
    position: absolute;
    inset: 0;
    transform-origin: 0 50%;
    background: var(--fg);
  }
  .ghost {
    opacity: 0.25;
  }
  .mover {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .thumb {
    position: absolute;
    left: -7px;
    top: 50%;
    width: 14px;
    height: 14px;
    margin-top: -7px;
    border-radius: 50%;
    background: var(--fg);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.3);
    transform: scale(0);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .active .thumb,
  .scrubber:focus-visible .thumb {
    transform: scale(1);
  }
  .dragging .thumb {
    transform: scale(1.25);
  }
  .bubble {
    position: absolute;
    left: 0;
    bottom: 100%;
    padding: 3px 7px;
    border-radius: var(--radius-xs);
    background: var(--fg);
    color: var(--bg);
    font-size: 11px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    opacity: 0;
    transform: translate(-50%, 4px);
    transition:
      opacity var(--dur-1) var(--ease-out),
      transform var(--dur-2) var(--ease-out);
  }
  .active .bubble {
    opacity: 1;
    transform: translate(-50%, -6px);
  }
</style>
