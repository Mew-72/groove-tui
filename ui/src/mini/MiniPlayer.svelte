<script lang="ts">
  import { untrack } from 'svelte';
  import { cleanTitle, formatTime, spokenTime } from '../lib/format';
  import { PositionInterpolator } from '../lib/interpolate';
  import { epochNow } from '../lib/mini/protocol';
  import type { MiniModel } from '../lib/mini/model.svelte';
  import Icon from '../components/Icon.svelte';
  import Marquee from '../components/Marquee.svelte';
  import Cassette from './Cassette.svelte';

  interface Props {
    model: MiniModel;
    /** The window this UI lives in (differs from `window` inside Document PiP). */
    win: Window;
  }
  let { model, win }: Props = $props();

  const snap = $derived(model.snapshot);
  const track = $derived(snap?.track ?? null);
  const status = $derived(snap?.status ?? 'idle');
  const playing = $derived(status === 'playing');
  const duration = $derived(snap?.durationSecs ?? 0);
  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  // ---- reduced motion & theme follow the mini window -----------------------------------
  let reducedMotion = $state(false);
  $effect(() => {
    const mq = win.matchMedia('(prefers-reduced-motion: reduce)');
    const update = () => (reducedMotion = mq.matches);
    update();
    mq.addEventListener('change', update);
    return () => mq.removeEventListener('change', update);
  });
  $effect(() => {
    if (snap) win.document.documentElement.dataset.theme = snap.theme;
  });
  $effect(() => {
    win.document.title = track ? `${cleanTitle(track.title)} · Groove mini` : 'Groove mini player';
  });

  // ---- position: same smoothing as the main window, fed by snapshots --------------------
  const interp = new PositionInterpolator();
  let trackId: string | null = null;
  // Paused positions don't depend on time; while playing the frame clock below sets this.
  let now = $state(0);
  let version = $state(0);

  $effect(() => {
    const s = snap;
    if (!s) return;
    untrack(() => {
      const t = win.performance.now();
      const id = s.track?.id ?? null;
      if (id !== trackId) {
        trackId = id;
        interp.reset(t, s.durationSecs);
      }
      const age = s.status === 'playing' ? Math.max(0, (epochNow() - s.sampledAt) / 1000) : 0;
      interp.setPlaying(s.status === 'playing', t);
      interp.ingest(s.positionSecs + age, s.durationSecs, t);
      version++;
    });
  });

  // Frame clock owned by this window, so it keeps running when the main window is hidden.
  $effect(() => {
    if (!playing) return;
    let raf = 0;
    const tick = (t: number) => {
      now = t;
      raf = win.requestAnimationFrame(tick);
    };
    raf = win.requestAnimationFrame(tick);
    return () => win.cancelAnimationFrame(raf);
  });

  let scrubSecs = $state<number | null>(null);
  const position = $derived.by(() => {
    void version;
    return scrubSecs ?? interp.position(now);
  });
  const progress = $derived(duration > 0 ? Math.min(1, position / duration) : 0);
  const getProgress = () => (duration > 0 ? Math.min(1, (scrubSecs ?? interp.position(win.performance.now())) / duration) : 0);

  function seek(secs: number) {
    const target = Math.max(0, Math.min(duration || secs, secs));
    interp.seek(target, win.performance.now());
    untrack(() => version++);
    model.send({ name: 'seek', secs: target });
  }

  // ---- progress bar: click / drag / keys -----------------------------------------------
  let bar: HTMLDivElement | undefined = $state();
  let dragging = $state(false);
  function secsAt(clientX: number) {
    if (!bar) return 0;
    const r = bar.getBoundingClientRect();
    return Math.min(1, Math.max(0, (clientX - r.left) / r.width)) * duration;
  }
  function onBarDown(e: PointerEvent) {
    if (!track || duration <= 0 || e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragging = true;
    scrubSecs = secsAt(e.clientX);
  }
  function onBarMove(e: PointerEvent) {
    if (dragging) scrubSecs = secsAt(e.clientX);
  }
  function onBarUp() {
    if (!dragging) return;
    dragging = false;
    if (scrubSecs !== null) seek(scrubSecs);
    scrubSecs = null;
  }
  function onBarKey(e: KeyboardEvent) {
    const step = e.key === 'ArrowRight' || e.key === 'ArrowUp' ? 5 : e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? -5 : 0;
    if (step === 0 && e.key !== 'Home' && e.key !== 'End') return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Home') seek(0);
    else if (e.key === 'End') seek(Math.max(0, duration - 1));
    else seek(position + step);
  }

  // ---- keyboard shortcuts inside the mini window ---------------------------------------
  $effect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey) return;
      const el = e.target as HTMLElement | null;
      const ownKeys = el?.closest?.('button, [role="slider"], input');
      if (e.key === ' ' && !ownKeys) {
        e.preventDefault();
        model.send({ name: 'toggle' });
      } else if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && !el?.closest?.('[role="slider"]')) {
        e.preventDefault();
        const fwd = e.key === 'ArrowRight';
        if (e.shiftKey) model.send({ name: fwd ? 'next' : 'previous' });
        else if (track) seek(position + (fwd ? 5 : -5));
      } else if (e.key === 'Escape' && queueOpen) {
        queueOpen = false;
      }
    };
    win.addEventListener('keydown', onKey);
    return () => win.removeEventListener('keydown', onKey);
  });

  let queueOpen = $state(false);

  const title = $derived(track ? cleanTitle(track.title) : model.connected ? 'Nothing playing' : 'Waiting for Groove…');
  const artists = $derived(
    track ? track.artists || 'Unknown artist' : model.connected ? 'Pick a song in the main window' : 'Open the main window to reconnect',
  );
  const statusNote = $derived(
    status === 'loading' ? 'Finding the stream…' : status === 'error' ? (snap?.message ?? 'Playback failed') : '',
  );
  const playLabel = $derived(status === 'playing' ? 'Pause' : status === 'loading' ? 'Loading' : status === 'error' ? 'Retry' : 'Play');
</script>

<div class="frame">
<div class="mini" class:playing class:dragging role="region" aria-label="Mini player">
  <div class="info" data-tauri-drag-region>
    <div class="meta" data-tauri-drag-region>
      {#key track?.id ?? 'none'}
        <div class="meta-inner">
          <Marquee text={title} class="m-title" speed={26} />
          <Marquee text={artists} class="m-artist" speed={22} />
        </div>
      {/key}
    </div>

    <div class="timeline">
      <div
        class="bar"
        bind:this={bar}
        role="slider"
        tabindex={track && duration > 0 ? 0 : -1}
        aria-label="Seek"
        aria-disabled={!track || duration <= 0}
        aria-valuemin={0}
        aria-valuemax={Math.round(duration)}
        aria-valuenow={Math.round(position)}
        aria-valuetext={track ? `${spokenTime(position)} of ${spokenTime(duration)}` : 'Nothing playing'}
        onpointerdown={onBarDown}
        onpointermove={onBarMove}
        onpointerup={onBarUp}
        onpointercancel={onBarUp}
        onkeydown={onBarKey}
      >
        <div class="rail"><div class="fill" style:transform="scaleX({progress})"></div></div>
        <div class="mover" style:transform="translateX({progress * 100}%)"><span class="knob"></span></div>
      </div>
      <div class="times" aria-hidden="true">
        <span>{formatTime(position).padStart(5, '0')}</span>
        <span class="total">{formatTime(duration).padStart(5, '0')}</span>
      </div>
    </div>

    <div class="controls">
      <button class="round" aria-label="Previous track" title="Previous (Shift+←)" disabled={!snap?.canGoBack} onclick={() => model.send({ name: 'previous' })}>
        <Icon name="prev" size={15} />
      </button>
      <button
        class="round main"
        class:pause={playing || status === 'loading'}
        class:loading={status === 'loading'}
        aria-label={playLabel}
        title="{playLabel} (Space)"
        disabled={!track && (snap?.queue.length ?? 0) === 0}
        onclick={() => model.send({ name: 'toggle' })}
      >
        <span class="g play"><Icon name="play" size={16} /></span>
        <span class="g pausei"><Icon name="pause" size={16} /></span>
      </button>
      <button class="round" aria-label="Next track" title="Next (Shift+→)" disabled={(snap?.queue.length ?? 0) === 0} onclick={() => model.send({ name: 'next' })}>
        <Icon name="next" size={15} />
      </button>
    </div>

    {#if statusNote}<p class="note" role="status">{statusNote}</p>{/if}

    <div class="bottom">
      <button class="round small" aria-label="Up next" aria-expanded={queueOpen} title="Up next" onclick={() => (queueOpen = !queueOpen)}>
        <Icon name="list" size={15} />
        {#if (snap?.queue.length ?? 0) > 0}<span class="badge">{snap?.queue.length}</span>{/if}
      </button>
    </div>
  </div>

  <div class="art">
    <Cassette {track} running={playing} {getProgress} counter={position} {win} {reducedMotion} />
    <div class="drag" data-tauri-drag-region aria-hidden="true"></div>

    <div class="queue" class:open={queueOpen} inert={!queueOpen} aria-label="Up next">
      <p class="q-head">Up next</p>
      {#if (snap?.queue.length ?? 0) > 0}
        <ol>
          {#each snap?.queue ?? [] as t, i (t.id + i)}
            <li><span class="q-i">{i + 1}</span><span class="q-t">{cleanTitle(t.title)}</span><span class="q-d">{formatTime(t.duration_secs)}</span></li>
          {/each}
        </ol>
      {:else}
        <p class="q-empty">Queue is empty. Add songs from the main window.</p>
      {/if}
    </div>
  </div>

  <div class="win-btns">
    <button class="win-btn" aria-label="Back to the full player" title="Back to the full player" onclick={() => model.expand()}>
      <Icon name="expand" size={14} />
    </button>
    <button class="win-btn" aria-label="Close mini player" title="Close" onclick={() => model.close()}>
      <Icon name="close" size={14} />
    </button>
  </div>
  {#if isTauri}<span class="sr-only">Drag the artwork to move this window.</span>{/if}
</div>
</div>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    height: 100%;
    overflow: hidden;
    background: var(--bg);
  }
  /* The size container; layouts below restyle .mini based on it. */
  .frame {
    container-type: size;
    height: 100vh;
    width: 100vw;
  }
  .mini {
    position: relative;
    height: 100%;
    width: 100%;
    display: grid;
    grid-template-columns: minmax(140px, 38%) 1fr;
    gap: 14px;
    padding: 14px;
    box-sizing: border-box;
    background: var(--bg);
    color: var(--fg);
    font-family: var(--font-sans);
    user-select: none;
  }

  /* ---- left: info and controls ---- */
  .info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 2px 0 0 4px;
  }
  .meta {
    display: grid;
    min-width: 0;
  }
  .meta-inner {
    grid-area: 1 / 1;
    min-width: 0;
    animation: meta-in var(--dur-3) var(--ease-out) both;
  }
  .meta :global(.m-title) {
    font-size: 17px;
    font-weight: 700;
    letter-spacing: -0.02em;
    line-height: 1.2;
  }
  .meta :global(.m-artist) {
    font-size: 12.5px;
    color: var(--fg-muted);
    line-height: 1.35;
  }
  .timeline {
    margin-top: 10px;
  }
  .bar {
    position: relative;
    height: 14px;
    cursor: pointer;
    touch-action: none;
    border-radius: 999px;
  }
  .bar[aria-disabled='true'] {
    cursor: default;
    opacity: 0.5;
  }
  .rail {
    position: absolute;
    left: 0;
    right: 0;
    top: 50%;
    height: 3px;
    margin-top: -1.5px;
    border-radius: 999px;
    background: var(--line-strong);
    overflow: hidden;
    transition: transform var(--dur-2) var(--ease-out);
  }
  .bar:hover .rail,
  .dragging .rail {
    transform: scaleY(1.6);
  }
  .fill {
    position: absolute;
    inset: 0;
    background: var(--fg);
    transform-origin: 0 50%;
  }
  .mover {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .knob {
    position: absolute;
    left: -5px;
    top: 50%;
    width: 10px;
    height: 10px;
    margin-top: -5px;
    border-radius: 50%;
    background: var(--fg);
    transform: scale(0);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .bar:hover .knob,
  .bar:focus-visible .knob,
  .dragging .knob {
    transform: scale(1);
  }
  .times {
    display: flex;
    justify-content: space-between;
    margin-top: 2px;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    color: var(--fg-muted);
  }
  .total {
    color: var(--fg-faint);
  }
  .controls {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
  .round {
    position: relative;
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    background: var(--surface-hover);
    color: var(--fg);
    transition:
      transform var(--dur-2) var(--ease-spring),
      opacity var(--dur-2);
  }
  .round.main {
    background: var(--fg);
    color: var(--bg);
  }
  .round:hover:not(:disabled) {
    transform: scale(1.08);
  }
  .round:active:not(:disabled) {
    transform: scale(0.9);
  }
  .round:disabled {
    opacity: 0.35;
  }
  .round:focus-visible {
    border-radius: 50%;
  }
  .g {
    grid-area: 1 / 1;
    display: grid;
    transition:
      transform var(--dur-3) var(--ease-spring),
      opacity var(--dur-2);
  }
  .play {
    transform: translateX(1px);
  }
  .pausei {
    opacity: 0;
    transform: rotate(-90deg) scale(0.4);
  }
  .pause .play {
    opacity: 0;
    transform: rotate(90deg) scale(0.4);
  }
  .pause .pausei {
    opacity: 1;
    transform: none;
  }
  .loading .pausei {
    opacity: 0.4;
    animation: breathe 1s ease-in-out infinite;
  }
  .note {
    margin: 8px 0 0;
    font-size: 11px;
    color: var(--fg-muted);
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .bottom {
    margin-top: auto;
    padding-top: 8px;
  }
  .round.small {
    width: 30px;
    height: 30px;
  }
  .badge {
    position: absolute;
    top: -3px;
    right: -5px;
    min-width: 15px;
    height: 15px;
    padding: 0 4px;
    border-radius: 999px;
    background: var(--fg);
    color: var(--bg);
    font-size: 9.5px;
    font-weight: 700;
    line-height: 15px;
    text-align: center;
  }

  /* ---- right: artwork ---- */
  .art {
    position: relative;
    display: grid;
    place-items: center;
    min-width: 0;
    min-height: 0;
    border-radius: 14px;
    overflow: hidden;
  }
  /* Fit the 16:10 deck inside the column whichever side is the limit. */
  .art {
    container-type: size;
  }
  .art :global(.cassette) {
    width: min(100cqw, 100cqh * 1.6);
    height: auto;
  }
  .drag {
    position: absolute;
    inset: 0;
    cursor: grab;
  }
  .queue {
    position: absolute;
    inset: 0;
    padding: 12px 14px;
    overflow: auto;
    border-radius: 14px;
    background: var(--panel);
    color: var(--panel-fg);
    opacity: 0;
    transform: translateY(8px);
    pointer-events: none;
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-3) var(--ease-out);
  }
  .queue.open {
    opacity: 1;
    transform: none;
    pointer-events: auto;
  }
  .q-head {
    margin: 0 0 6px;
    font-family: var(--font-pixel);
    font-size: 11px;
    color: var(--panel-muted);
  }
  .queue ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 4px;
  }
  .queue li {
    display: grid;
    grid-template-columns: 16px 1fr auto;
    gap: 8px;
    font-size: 12px;
  }
  .q-i,
  .q-d {
    color: var(--panel-muted);
    font-variant-numeric: tabular-nums;
  }
  .q-t {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .q-empty {
    margin: 0;
    font-size: 12px;
    color: var(--panel-muted);
  }

  /* ---- window buttons ---- */
  .win-btns {
    position: absolute;
    top: 18px;
    right: 18px;
    display: flex;
    gap: 4px;
    z-index: 2;
    opacity: 0.55;
    transition: opacity var(--dur-2);
  }
  .mini:hover .win-btns,
  .win-btns:focus-within {
    opacity: 1;
  }
  .win-btn {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: rgba(0, 0, 0, 0.55);
    color: #f4f4f2;
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .win-btn:hover {
    transform: scale(1.12);
  }
  .win-btn:focus-visible {
    border-radius: 50%;
  }

  /* ---- responsive layouts (the window is resizable) ---- */
  /* Tall: artwork on top, controls below. */
  @container (aspect-ratio < 1.15) {
    .mini {
      grid-template-columns: 1fr;
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .art {
      order: -1;
    }
    .info {
      padding-left: 0;
    }
    .bottom {
      display: none;
    }
  }
  /* Narrow: no artwork. */
  @container (width < 340px) and (aspect-ratio >= 1.15) {
    .mini {
      grid-template-columns: 1fr;
    }
    .art {
      display: none;
    }
    .win-btns .win-btn {
      background: var(--surface-hover);
      color: var(--fg);
    }
  }
  /* Short strip: one row, no times or queue. */
  @container (height < 140px) and (aspect-ratio >= 1.15) {
    .mini {
      padding: 10px 12px;
      gap: 10px;
    }
    .timeline {
      margin-top: 6px;
    }
    .times,
    .bottom,
    .note {
      display: none;
    }
    .controls {
      margin-top: 6px;
    }
    .round {
      width: 28px;
      height: 28px;
    }
    .win-btns {
      top: 8px;
      right: 8px;
    }
  }

  @keyframes meta-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  @keyframes breathe {
    50% {
      transform: scale(0.85);
    }
  }
</style>
