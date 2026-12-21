<script lang="ts">


  import { untrack } from 'svelte';


  import { cleanTitle, formatTime, spokenTime } from '../lib/format';


  import { PositionInterpolator } from '../lib/interpolate';


  import { epochNow, miniPaletteStyle } from '../lib/mini/protocol';


  import type { MiniModel } from '../lib/mini/model.svelte';


  import Icon from '../components/Icon.svelte';


  import Marquee from '../components/Marquee.svelte';


  import Cassette from './Cassette.svelte';

  import { EMPTY_HINT_MINI, EMPTY_TITLE, LOADING_NOTE, repeatInfo, sourceLabel } from '../lib/player-ui';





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


  let systemReduced = $state(false);

  $effect(() => {

    const mq = win.matchMedia('(prefers-reduced-motion: reduce)');

    const update = () => (systemReduced = mq.matches);

    update();

    mq.addEventListener('change', update);

    return () => mq.removeEventListener('change', update);

  });

  // The main window's setting (ui.reducedMotion) wins once a snapshot carries it.

  const reducedMotion = $derived(snap?.reducedMotion ?? systemReduced);

  $effect(() => {

    if (snap) win.document.documentElement.dataset.theme = snap.theme;

  });

  $effect(() => {

    // global.css keys its reduced-motion rules off this attribute.

    win.document.documentElement.dataset.motion = reducedMotion ? 'reduced' : 'full';

  });

  // Paper colours shared by the main window; hero.css's cream / near-black per theme otherwise.

  const paletteVars = $derived(miniPaletteStyle(snap?.palette));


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


      } else if ((e.key === 'r' || e.key === 'R') && !ownKeys) {


        model.send({ name: 'repeat' });


      }


    };


    win.addEventListener('keydown', onKey);


    return () => win.removeEventListener('keydown', onKey);


  });





  let queueOpen = $state(false);





  const title = $derived(track ? cleanTitle(track.title) : model.connected ? EMPTY_TITLE : 'Waiting for Groove…');

  const artists = $derived(

    track ? track.artists || 'Unknown artist' : model.connected ? EMPTY_HINT_MINI : 'Open the main window to reconnect',

  );

  const source = $derived(track ? sourceLabel(track.from_youtube) : null);

  const statusNote = $derived(

    status === 'loading' ? LOADING_NOTE : status === 'error' ? (snap?.message ?? 'Playback failed') : '',

  );

  const rep = $derived(repeatInfo(snap?.repeat ?? 'off'));

  const queueLen = $derived(snap?.queue.length ?? 0);

  const volPct = $derived(snap ? Math.round((snap.muted ? 0 : snap.volume) * 100) : 0);

  const silent = $derived(!snap || snap.muted || snap.volume === 0);

  let shuffled = $state(0);


  const playLabel = $derived(status === 'playing' ? 'Pause' : status === 'loading' ? 'Loading' : status === 'error' ? 'Retry' : 'Play');


</script>





<div class="frame" style={paletteVars}>

<div class="mini grain" class:playing class:dragging role="region" aria-label="Mini player">


  <div class="info">


    <div class="meta" class:movable={isTauri} data-tauri-drag-region>


      {#key track?.id ?? 'none'}


        <div class="meta-inner">


          <Marquee text={title} class="m-title" speed={26} />


          <Marquee text={source ? `${artists} · ${source}` : artists} class="m-artist" speed={20} />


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





    <!-- Same order as the main player: Shuffle, Prev, Play/Pause, Next, Repeat. -->

    <div class="controls">

      <button

        class="round small flat"

        aria-label="Shuffle upcoming queue"

        title={queueLen < 2 ? 'Shuffle queue (needs 2+ songs up next)' : 'Shuffle queue'}

        disabled={queueLen < 2}

        onclick={() => {

          model.send({ name: 'shuffle' });

          shuffled++;

        }}

      >

        {#key shuffled}<span class="g1" class:pulse={shuffled > 0}><Icon name="shuffle" size={14} /></span>{/key}

      </button>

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

      <button

        class="round small flat rep"

        class:on={rep.on}

        aria-label={rep.label}

        aria-pressed={rep.on}

        title="{rep.label} (R)"

        onclick={() => model.send({ name: 'repeat' })}

      >

        <Icon name={rep.icon} size={14} />

        {#if snap?.repeat === 'one'}<span class="rep-badge" aria-hidden="true">1</span>{/if}

      </button>

    </div>



    {#if statusNote}<p class="note" role="status">{statusNote}</p>{/if}



    <div class="bottom">

      <div class="vol">

        <button

          class="round small flat"

          aria-label={silent ? 'Unmute' : 'Mute'}

          aria-pressed={snap?.muted ?? false}

          title="Mute"

          disabled={!snap}

          onclick={() => model.send({ name: 'mute' })}

        >

          <Icon name={silent ? 'mute' : 'volume'} size={14} />

        </button>

        <input

          type="range"

          min="0"

          max="100"

          step="1"

          value={volPct}

          disabled={!snap}

          aria-label="Volume"

          aria-valuetext="{volPct}%"

          title="Volume {volPct}%"

          style:--fill="{volPct}%"

          oninput={(e) => model.send({ name: 'volume', value: Number(e.currentTarget.value) / 100 })}

          onkeydown={(e) => e.stopPropagation()}

        />

      </div>

      <button class="round small" aria-label="Up next" aria-expanded={queueOpen} title="Up next" onclick={() => (queueOpen = !queueOpen)}>


        <Icon name="list" size={15} />


        {#if queueLen > 0}<span class="badge">{queueLen}</span>{/if}


      </button>


    </div>


  </div>





  <div class="art">


    <Cassette {track} running={playing} {getProgress} counter={position} {win} {reducedMotion} />


    <div class="drag" data-tauri-drag-region aria-hidden="true"></div>





    <div class="queue" class:open={queueOpen} inert={!queueOpen} aria-label="Up next">


      <p class="q-head">Up next{#if queueLen > 0}<span class="q-count"> · {queueLen}</span>{/if}</p>


      {#if (snap?.queue.length ?? 0) > 0}


        <ol>


          {#each snap?.queue ?? [] as t, i (t.id + i)}


            <li><span class="q-i">{String(i + 1).padStart(2, '0')}</span><span class="q-t">{cleanTitle(t.title)}</span><span class="q-d">{formatTime(t.duration_secs)}</span></li>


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


  {#if isTauri}<span class="sr-only">Drag the artwork or the title to move this window.</span>{/if}


</div>


</div>





<style>


  :global(html),


  :global(body) {


    margin: 0;


    height: 100%;


    overflow: hidden;

    background: var(--art-paper);

  }

  /* The size container; layouts below restyle .mini based on it. */

  .frame {

    container-type: size;

    height: 100vh;

    width: 100vw;

  }

  .mini {

    /* Poster palette: --art-* come from the main window (style on .frame) or hero.css. */

    --m-ink: var(--art-ink);

    --m-paper: var(--art-paper);

    --m-muted: color-mix(in oklab, var(--art-ink) 64%, transparent);

    --m-line: color-mix(in oklab, var(--art-ink) 14%, transparent);

    --m-line-strong: color-mix(in oklab, var(--art-ink) 34%, transparent);

    --m-hover: color-mix(in oklab, var(--art-ink) 8%, transparent);

    --focus: var(--art-ink);

    position: relative;

    height: 100%;

    width: 100%;

    display: grid;

    /* Info column wide enough for the five-button transport row. */

    grid-template-columns: minmax(180px, 44%) 1fr;

    gap: 14px;

    padding: 14px;

    box-sizing: border-box;

    background: var(--m-paper);

    color: var(--m-ink);

    border: 1px solid var(--m-line-strong);

    border-radius: 8px;

    font-family: var(--font-sans);

    user-select: none;

    transition:

      background-color var(--poster-fade),

      color var(--poster-fade);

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


  /* Tauri starts a window drag only when the press lands on the element carrying
     data-tauri-drag-region itself, not on its children: let presses fall through the text to .meta. */
  .meta.movable,
  .meta.movable :global(*) {
    cursor: grab;
  }
  .meta :global(*) {
    pointer-events: none;
  }
  .meta :global(.m-title) {

    font-family: var(--font-serif);

    font-size: 23px;

    font-weight: 400;

    letter-spacing: -0.005em;

    line-height: 1.05;

  }

  .meta :global(.m-artist) {

    margin-top: 3px;

    font-size: 10.5px;

    font-weight: 500;

    letter-spacing: 0.14em;

    text-transform: uppercase;

    color: var(--m-muted);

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

    border-radius: 2px;

  }

  .bar[aria-disabled='true'] {

    cursor: default;

    opacity: 0.5;

  }

  /* Hairline rail; the played part is a 2px ink rule. */

  .rail {

    position: absolute;

    left: 0;

    right: 0;

    top: 50%;

    height: 1px;

    background: var(--m-line-strong);

  }

  .fill {

    position: absolute;

    left: 0;

    right: 0;

    top: -0.5px;

    height: 2px;

    background: var(--m-ink);

    transform-origin: 0 50%;

  }

  .mover {

    position: absolute;

    inset: 0;

    pointer-events: none;

  }

  /* A vertical tick marks the playhead. */

  .knob {

    position: absolute;

    left: -1px;

    top: 50%;

    width: 2px;

    height: 12px;

    margin-top: -6px;

    background: var(--m-ink);

    transform: scaleY(0.5);

    transition: transform var(--dur-2) var(--ease-out);

  }

  .bar:hover .knob,

  .bar:focus-visible .knob,

  .dragging .knob {

    transform: none;

  }

  .times {

    display: flex;

    justify-content: space-between;

    margin-top: 2px;

    font-size: 10px;

    font-weight: 500;

    letter-spacing: 0.12em;

    font-variant-numeric: tabular-nums;

    color: var(--m-muted);

  }

  .total {

    opacity: 0.8;

  }


  .controls {

    display: flex;

    align-items: center;

    gap: 5px;

    margin-top: 10px;

  }

  /* Secondary toggles (shuffle, repeat, mute) sit quieter than the transport, as in the main player. */

  .round.flat {

    background: transparent;

    border-color: transparent;

    color: var(--m-muted);

  }

  .round.flat:hover:not(:disabled) {

    color: var(--m-ink);

    border-color: var(--m-line-strong);

  }

  .g1 {

    display: grid;

  }

  .g1.pulse {

    animation: shuffle-pulse 520ms var(--ease-out);

  }

  @keyframes shuffle-pulse {

    40% {

      transform: scale(1.25) rotate(-8deg);

    }

  }

  .rep-badge {

    position: absolute;

    top: -1px;

    right: -2px;

    min-width: 11px;

    height: 11px;

    padding: 0 2px;

    border-radius: 0;

    background: var(--m-ink);

    color: var(--m-paper);

    font-family: var(--font-sans);

    font-size: 8px;

    font-weight: 600;

    line-height: 11px;

    text-align: center;

  }

  .vol {

    display: flex;

    align-items: center;

    gap: 2px;

    min-width: 0;

  }

  .vol input[type='range'] {

    appearance: none;

    width: 64px;

    min-width: 0;

    height: 16px;

    background: transparent;

    cursor: pointer;

  }

  .vol input[type='range']:disabled {

    opacity: 0.35;

    cursor: default;

  }

  .vol input[type='range']::-webkit-slider-runnable-track {

    height: 2px;

    border-radius: 1px;

    background: linear-gradient(90deg, var(--m-ink) var(--fill), var(--m-line-strong) var(--fill));

  }

  .vol input[type='range']::-webkit-slider-thumb {

    appearance: none;

    width: 2px;

    height: 10px;

    margin-top: -4px;

    border-radius: 1px;

    background: var(--m-ink);

  }

  /* Transport keys: square, hairline-boxed; Play is the one solid ink block. */

  .round {

    position: relative;

    display: grid;

    place-items: center;

    width: 34px;

    height: 34px;

    border: 1px solid var(--m-line-strong);

    border-radius: 4px;

    background: transparent;

    color: var(--m-ink);

    transition:

      background-color var(--dur-1) var(--ease-out),

      border-color var(--dur-1) var(--ease-out),

      opacity var(--dur-2);

  }

  .round.main {

    background: var(--m-ink);

    border-color: var(--m-ink);

    color: var(--m-paper);

  }

  .round:hover:not(:disabled) {

    background: var(--m-hover);

    border-color: var(--m-ink);

  }

  .round.main:hover:not(:disabled) {

    background: color-mix(in oklab, var(--art-ink) 86%, var(--art-paper));

  }

  .round:active:not(:disabled) {

    transform: translateY(1px);

  }

  .round:disabled {

    opacity: 0.35;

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

    font-size: 10px;

    letter-spacing: 0.1em;

    text-transform: uppercase;

    color: var(--m-muted);


    overflow: hidden;


    display: -webkit-box;


    -webkit-line-clamp: 2;


    line-clamp: 2;


    -webkit-box-orient: vertical;


  }


  .bottom {

    margin-top: auto;

    padding-top: 8px;

    display: flex;

    align-items: center;

    justify-content: space-between;

    gap: 8px;

  }


  .round.small {


    width: 30px;


    height: 30px;


  }


  /* Active toggle: full-strength glyph in a hairline box on a tint. */

  .round.rep.on {

    color: var(--m-ink);

    border-color: var(--m-ink);

    background: var(--m-hover);

  }

  .badge {

    position: absolute;

    top: -4px;

    right: -6px;

    min-width: 15px;

    height: 15px;

    padding: 0 3px;

    border-radius: 0;

    background: var(--m-ink);

    color: var(--m-paper);

    font-size: 9px;

    font-weight: 600;

    letter-spacing: 0.04em;

    line-height: 15px;

    text-align: center;

    font-variant-numeric: tabular-nums;

  }



  /* ---- right: artwork ---- */

  .art {

    position: relative;

    display: grid;

    place-items: center;

    min-width: 0;

    min-height: 0;

    border-radius: 6px;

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

    padding: 10px 14px 12px;

    overflow: auto;

    border: 1px solid var(--m-line-strong);

    border-radius: 6px;

    background: var(--m-paper);

    color: var(--m-ink);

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

    margin: 0;

    padding-bottom: 5px;

    border-bottom: 1px solid var(--m-line-strong);

    font-size: 10px;

    font-weight: 500;

    letter-spacing: 0.14em;

    text-transform: uppercase;

    color: var(--m-muted);

  }

  .q-count {

    font-variant-numeric: tabular-nums;

  }

  .queue ol {

    list-style: none;

    margin: 0;

    padding: 0;

    display: grid;

  }

  .queue li {

    display: grid;

    grid-template-columns: 20px 1fr auto;

    gap: 8px;

    padding: 5px 0;

    font-size: 12px;

  }

  .queue li + li {

    border-top: 1px solid var(--m-line);

  }

  .q-i,

  .q-d {

    color: var(--m-muted);

    font-size: 10.5px;

    letter-spacing: 0.06em;

    font-variant-numeric: tabular-nums;

  }


  .q-t {


    overflow: hidden;


    text-overflow: ellipsis;


    white-space: nowrap;


  }


  .q-empty {

    margin: 0;

    padding-top: 8px;

    font-size: 12px;

    color: var(--m-muted);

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

    border: 1px solid var(--m-line-strong);

    border-radius: 40px;

    background: var(--m-paper);

    color: var(--m-ink);

    transition:

      background-color var(--dur-1),

      border-color var(--dur-1);

  }

  .win-btn:hover {

    border-color: var(--m-ink);

    background: color-mix(in oklab, var(--art-ink) 8%, var(--art-paper));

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
