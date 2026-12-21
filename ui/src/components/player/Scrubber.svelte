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

  // ARIA values only need second-granularity. Deriving them from the rounded position keeps
  // the spokenTime() string work off the per-frame path (pos updates ~20 Hz while playing).
  const posRounded = $derived(Math.round(pos));
  const durationRounded = $derived(Math.round(duration));
  const loading = $derived(player.loading);
  const valueText = $derived(
    loading ? 'Loading' : enabled ? `${spokenTime(posRounded)} of ${spokenTime(durationRounded)}` : 'Nothing playing',
  );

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
  class:loading
  role="slider"
  tabindex={enabled ? 0 : -1}
  aria-label="Seek"
  aria-disabled={!enabled}
  aria-valuemin={0}
  aria-valuemax={durationRounded}
  aria-valuenow={posRounded}
  aria-valuetext={valueText}
  onpointerenter={() => (hovering = true)}
  onpointerleave={() => (hovering = false)}
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onpointercancel={onPointerCancel}
  onlostpointercapture={onPointerUp}
  onkeydown={onKeyDown}
>
  <span class="ticks" aria-hidden="true"></span>
  <div class="rail" bind:this={rail}>
    <div class="ghost" style:transform="scaleX({hovering && !dragging ? hoverFrac : 0})"></div>
    <div class="fill" style:transform="scaleX({frac})"></div>
    {#if loading}<div class="sweep" aria-hidden="true"></div>{/if}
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
    height: 2px;
    margin-top: -1px;
    background: var(--np-line-strong, var(--line-strong));
    overflow: hidden;
    transition: transform var(--dur-2) var(--ease-out);
  }
  .active .rail {
    transform: scaleY(2);
  }
  /* Poster ruler: hairline ticks at each quarter, under the rail. */
  .ticks {
    position: absolute;
    left: 0;
    right: 0;
    top: 50%;
    height: 9px;
    margin-top: -4.5px;
    pointer-events: none;
    opacity: 0.55;
    background: repeating-linear-gradient(
      90deg,
      var(--np-line-strong, var(--line-strong)) 0 1px,
      transparent 1px 25%
    );
  }
  .ticks::after {
    content: '';
    position: absolute;
    right: 0;
    top: 0;
    width: 1px;
    height: 100%;
    background: var(--np-line-strong, var(--line-strong));
  }
  .fill,
  .ghost {
    position: absolute;
    inset: 0;
    transform-origin: 0 50%;
    background: var(--fg);
  }
  /* The fill is re-scaled every animation frame while playing; keep it on its own layer so
     the per-frame update is a compositor transform, never a paint of the rail. */
  .fill {
    will-change: transform;
  }
  .ghost {
    opacity: 0.25;
  }
  /* Indeterminate sweep while the stream is being fetched. */
  .scrubber.loading {
    opacity: 1;
  }
  .sweep {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 30%;
    background: linear-gradient(90deg, transparent, var(--fg), transparent);
    opacity: 0.55;
    animation: sweep 1.3s var(--ease-in-out) infinite;
  }
  @keyframes sweep {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(340%);
    }
  }
  :global([data-motion='reduced']) .sweep {
    animation: none;
    width: 100%;
    opacity: 0.3;
  }
  .mover {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  /* The thumb mover translates every frame alongside the fill; same reasoning. */
  .mover:not(.bubble-mover) {
    will-change: transform;
  }
  .thumb {
    position: absolute;
    left: -6px;
    top: 50%;
    width: 12px;
    height: 12px;
    margin-top: -6px;
    /* Square, like the corner marks of the poster's boxes. */
    background: var(--fg);
    box-shadow: 0 0 0 3px var(--np-surface, var(--bg));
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
