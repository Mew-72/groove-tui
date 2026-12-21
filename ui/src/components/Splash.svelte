<script lang="ts" module>
  export interface SplashStep {
    label: string;
    done: boolean;
  }
</script>

<script lang="ts">
  /**
   * Startup poster. Shown over the app until the real startup steps finish (at least
   * MIN_MS so it never flashes, at most MAX_MS so a stuck init never blocks), then slides up
   * to reveal the app. Under reduced motion it holds still and fades. The exit start/end is
   * published on the `splash` store so Home's masthead enters as the sheet lifts.
   * The record sits exactly where index.html's CSS pre-splash drew it, so the handover is seamless.
   */
  import { onMount, untrack } from 'svelte';
  import { splash } from '../lib/stores/splash.svelte';

  interface Props {
    steps: SplashStep[];
    ondone: () => void;
  }

  let { steps, ondone }: Props = $props();

  // Lifts as soon as the local startup work is done: never on network (feed) or a slow cover.
  // The record needs ~1.55 s to form (see .form below); hold a short beat after it closes.
  const MIN_MS = 1900;
  const MAX_MS = 3200;
  const EXIT_MS = 820;

  let minElapsed = $state(false);
  let timedOut = $state(false);
  let leaving = $state(false);

  const doneCount = $derived(steps.filter((s) => s.done).length);
  const allDone = $derived(doneCount === steps.length);
  const progress = $derived(leaving ? 1 : steps.length ? doneCount / steps.length : 1);
  const label = $derived(leaving ? 'Needle down' : (steps.find((s) => !s.done)?.label ?? 'Needle down'));
  const counter = $derived(`${String(Math.min(doneCount + 1, steps.length)).padStart(2, '0')}/${String(steps.length).padStart(2, '0')}`);

  // The exit timer lives outside the effect. The effect reads `leaving` and then sets it, so it
  // re-runs once; a cleanup returned from it would cancel this timer and the splash would never
  // be removed (it would stay on top of the app, invisible, and swallow every click).
  let exitTimer: ReturnType<typeof setTimeout> | undefined;

  onMount(() => {
    const t1 = setTimeout(() => (minElapsed = true), MIN_MS);
    const t2 = setTimeout(() => (timedOut = true), MAX_MS);
    return () => {
      clearTimeout(t1);
      clearTimeout(t2);
      clearTimeout(exitTimer);
    };
  });

  $effect(() => {
    if (leaving || !minElapsed || !(allDone || timedOut)) return;
    untrack(() => {
      leaving = true;
      // Tell the page underneath now, so its entrance plays while the sheet lifts.
      splash.phase = 'leaving';
      exitTimer = setTimeout(
        () => {
          splash.phase = 'done';
          ondone();
        },
        EXIT_MS,
      );
    });
  });
</script>

<div
  class="splash paper"
  class:leaving
  data-motion-free
  role="status"
  aria-live="polite"
  aria-busy={!leaving}
  aria-label="Loading Groove"
>
  <div class="grain-layer grain" aria-hidden="true"></div>

  <header class="top" aria-hidden="true">
    <span class="brand">Groove/33</span>
    <span class="poster-label">Vol. 01 &middot; Stereo</span>
  </header>
  <hr class="poster-rule top-rule" aria-hidden="true" />

  <div class="stage" aria-hidden="true">
    <span class="word-mask"><span class="word">Groove</span></span>
    <span class="poster-ring ring"></span>
    <div class="record">
      <!-- .form reveals the disc from the top, spreading down both sides until they meet at the bottom. -->
      <div class="form">
        <div class="disc">
          <span class="label-disc"><span class="label-text">33</span></span>
        </div>
      </div>
      <span class="sheen"></span>
    </div>
  </div>

  <aside class="note" aria-hidden="true">
    <span class="poster-label">33&#8531; rpm</span>
    <span class="poster-label">Cat. GRV-001</span>
  </aside>

  <footer class="bottom">
    <div class="progress" aria-hidden="true">
      <span class="track"></span>
      <span class="fill" style:transform="scaleX({progress})"></span>
    </div>
    <div class="row">
      <span class="poster-label status">{label}</span>
      <span class="poster-label count" aria-hidden="true">{counter}</span>
    </div>
  </footer>
</div>

<style>
  /* The reveal angle must be a registered property so it can be animated. */
  @property --sweep {
    syntax: '<angle>';
    inherits: false;
    initial-value: 0deg;
  }

  .splash {
    /* One fixed, calm palette: the splash never takes the cover art or the app theme, so nothing
       changes colour while it plays. Same values as the pre-splash in index.html. */
    --art-paper: #ede5db;
    --art-ink: #1e152c;
    --art-accent: #3b1f6e;
    --art-accent2: #a9783f;
    --art-glow: rgb(59 31 110 / 0.32);
    --record: min(46vh, 38vw, 420px);
    position: fixed;
    inset: 0;
    z-index: 1000;
    overflow: hidden;
    display: grid;
    grid-template-rows: auto auto 1fr auto;
    padding: var(--space-5) var(--gutter-page);
    transform: translateY(0);
  }
  .grain-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }

  .top {
    position: relative;
    z-index: 2;
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: baseline;
    gap: var(--space-6);
    padding-bottom: var(--space-3);
  }
  .brand {
    font-family: var(--font-pixel);
    font-size: var(--text-xs);
    letter-spacing: 0.04em;
    color: var(--art-accent);
  }
  .top-rule {
    position: relative;
    z-index: 2;
  }

  /* The record sits dead centre of the viewport, matching index.html's pre-splash. */
  .stage {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    pointer-events: none;
  }
  .stage > * {
    grid-area: 1 / 1;
  }
  .word-mask {
    display: block;
    overflow: hidden;
    padding-bottom: 0.06em;
    font-family: var(--font-serif);
    font-size: min(23vw, 44vh);
    line-height: 0.82;
  }
  .word {
    display: block;
    text-transform: uppercase;
    letter-spacing: -0.035em;
    color: var(--art-accent);
    transition: color var(--poster-fade);
    animation: rise 900ms var(--ease-out) 1000ms both;
  }
  .ring {
    --ring-size: calc(var(--record) * 2.1);
    --ring-aspect: 3.2;
    --ring-tilt: -9deg;
    color: var(--art-ink);
    animation: fade 1000ms var(--ease-out) 1100ms both;
  }

  .record {
    position: relative;
    width: var(--record);
    aspect-ratio: 1;
    border-radius: 50%;
    box-shadow:
      0 0 0 1px rgb(0 0 0 / 0.2),
      0 30px 80px -30px var(--art-glow);
    /* The soft shadow arrives once the disc has closed. */
    animation: shadow-in 700ms ease-out 1300ms both;
  }
  /* The disc is drawn by a conic mask centred on the top: it starts as a hairline at 12 o'clock,
     grows down both sides at the same pace and the two edges meet at 6 o'clock. */
  .form {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    --sweep: 0deg;
    -webkit-mask-image: conic-gradient(
      from calc(var(--sweep) * -1) at 50% 50%,
      #000 calc(var(--sweep) * 2),
      transparent 0
    );
    mask-image: conic-gradient(from calc(var(--sweep) * -1) at 50% 50%, #000 calc(var(--sweep) * 2), transparent 0);
    animation: form 1300ms cubic-bezier(0.65, 0, 0.35, 1) 250ms both;
  }
  .disc {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background:
      repeating-radial-gradient(circle, #121014 0 1.1px, #1c1a20 1.6px 2.6px),
      #121014;
    /* Starts turning only once the disc is whole. */
    animation: spin 1.8s linear infinite 1550ms;
  }
  .label-disc {
    width: 31%;
    aspect-ratio: 1;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: radial-gradient(circle closest-side, var(--art-paper) 0 14%, var(--art-accent) 14.6%);
    transition: background-color var(--poster-fade);
  }
  .label-text {
    font-family: var(--font-pixel);
    font-size: calc(var(--record) * 0.05);
    color: var(--art-paper);
    transform: translateY(-160%);
  }
  /* Static light catch: does not rotate, so the spin reads as vinyl, not as a spinning image. */
  .sheen {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: conic-gradient(
      from 30deg,
      transparent 0 10%,
      rgb(255 255 255 / 0.09) 14%,
      transparent 20% 60%,
      rgb(255 255 255 / 0.06) 64%,
      transparent 70%
    );
    pointer-events: none;
  }

  .note {
    position: absolute;
    right: var(--gutter-page);
    top: 50%;
    z-index: 2;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    text-align: right;
    transform: translateY(calc(var(--record) * 0.5 + var(--space-4)));
    animation: fade 600ms var(--ease-out) 1300ms both;
  }

  .bottom {
    grid-row: 4;
    position: relative;
    z-index: 2;
    display: grid;
    gap: var(--space-3);
    animation: fade 520ms var(--ease-out) 120ms both;
  }
  .progress {
    position: relative;
    height: 1px;
  }
  .progress > span {
    position: absolute;
    inset: 0;
    background: currentColor;
  }
  .track {
    opacity: 0.2;
  }
  .fill {
    transform-origin: left center;
    transition: transform 600ms var(--ease-out);
  }
  .row {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
  }
  .status {
    opacity: 0.9;
  }

  /* Exit: the whole sheet slides up and away; the record lags a little behind it. */
  .splash.leaving {
    /* Once it starts leaving it must never catch a click, whatever happens to its timers. */
    pointer-events: none;
    transform: translateY(-100%);
    transition:
      transform 760ms var(--ease-in-out) 60ms,
      background-color var(--poster-fade),
      color var(--poster-fade);
  }
  .splash.leaving .record {
    transform: translateY(12vh);
    transition: transform 760ms var(--ease-in-out) 60ms;
  }

  @keyframes form {
    from {
      --sweep: 0deg;
    }
    to {
      --sweep: 180deg;
    }
  }
  @keyframes shadow-in {
    from {
      box-shadow:
        0 0 0 1px rgb(0 0 0 / 0),
        0 30px 80px -30px transparent;
    }
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes rise {
    from {
      transform: translateY(105%);
    }
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
</style>
