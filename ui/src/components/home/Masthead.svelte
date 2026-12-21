<script module lang="ts">
  /** The masthead entrance plays once per app load, not on every return to Home. */
  let entered = false;
</script>

<script lang="ts">
  /**
   * The Home masthead: the GROOVE/33 wordmark (set tight, never spread across the width) with a
   * colour block and disc beside it, then the time-of-day greeting in serif. Its height is capped:
   * on short windows (< 600px) it collapses to one slim line, a small wordmark inline with the
   * greeting. The only part of Home that moves: a once-per-launch letter entrance (held while the
   * splash covers the page) and pointer parallax (never page scroll), both off under reduced
   * motion / parallax off.
   */
  import { onMount, untrack } from 'svelte';
  import { greeting } from '../../lib/feed-build';
  import { parallax } from '../../lib/parallax';
  import { splash } from '../../lib/stores/splash.svelte';
  import { resolveReducedMotion, ui } from '../../lib/stores/ui.svelte';
  import { WORDMARK } from './poster';

  /** ui.init() runs after Home first mounts, so read the OS preference directly too. */
  function motionReduced(): boolean {
    if (ui.reducedMotion) return true;
    const sys = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
    return resolveReducedMotion(ui.motionPref, sys);
  }

  const ENTER_MS = 1400;
  /** Splash.svelte's own ceiling is 2.5 s; this only covers a splash that never reports. */
  const SPLASH_CEILING_MS = 3000;
  let phase = $state<'wait' | 'run' | 'done'>(entered || motionReduced() ? 'done' : 'wait');

  let now = $state(new Date());
  const hello = $derived(greeting(now.getHours()));
  const dateLine = $derived(now.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' }));

  let timer: ReturnType<typeof setTimeout> | undefined;
  let ceiling: ReturnType<typeof setTimeout> | undefined;
  function run() {
    clearTimeout(ceiling);
    if (phase !== 'wait') return;
    phase = motionReduced() ? 'done' : 'run';
    timer = setTimeout(() => (phase = 'done'), ENTER_MS);
  }

  // Start the entrance the moment the splash begins to lift (its exit start is published on the
  // splash store), so the wordmark rises while the sheet slides away rather than after it.
  $effect(() => {
    if (phase === 'wait' && splash.revealed) untrack(run);
  });

  onMount(() => {
    const tick = setInterval(() => (now = new Date()), 60_000);
    if (phase === 'done') return () => clearInterval(tick);
    entered = true;
    // Safety net only: a splash that never reports its exit must not hide the wordmark.
    if (phase === 'wait') ceiling = setTimeout(run, SPLASH_CEILING_MS);
    return () => {
      clearInterval(tick);
      clearTimeout(timer);
      clearTimeout(ceiling);
      if (phase !== 'done') phase = 'done';
    };
  });
</script>

<div
  class="mast"
  class:wait={phase === 'wait'}
  class:entering={phase === 'run'}
  use:parallax={{ strength: ui.reducedMotion || !ui.parallax ? 0 : 12 }}
>
  <div class="mark-row" aria-hidden="true">
    <div class="mark-layer" data-depth="-0.12">
      <div class="wordmark">
        {#each WORDMARK as ch, i (i)}
          <span class="ch" class:slash={ch === '/'} style:--i={i}>{ch}</span>
        {/each}
      </div>
    </div>
    <span class="deco">
      <span class="block" data-depth="0.28"><span class="block-mark pixel">33</span></span>
      <span class="disc" data-depth="0.5"></span>
    </span>
  </div>

  <div class="greet-row e">
    <h1 class="greet">{hello}<span class="dot">.</span></h1>
    <span class="poster-label date">{dateLine}</span>
  </div>
</div>

<style>
  /*
   * Tall windows: wordmark over the greeting. --mark is capped by the viewport height (about
   * 11% of it, 104px at most) so the masthead never takes more than about a quarter of Home.
   */
  .mast {
    --mark: clamp(40px, min(7vw, 11vh), 104px);
    position: relative;
    display: grid;
    justify-items: start;
    gap: clamp(8px, 1.6vh, 16px);
    min-width: 0;
  }

  /* ---------- wordmark + its colour block ---------- */
  .mark-row {
    display: flex;
    align-items: center;
    gap: calc(var(--mark) * 0.28);
    max-width: 100%;
    pointer-events: none;
  }
  .wordmark {
    display: flex;
    font-family: var(--font-heavy);
    font-size: var(--mark);
    font-weight: 700;
    line-height: 0.8;
    letter-spacing: -0.01em;
    white-space: nowrap;
    color: color-mix(in oklab, var(--art-ink) 86%, var(--art-accent));
    transition: color var(--poster-fade, 0.6s ease);
    user-select: none;
  }
  :global([data-theme='dark']) .wordmark {
    color: color-mix(in oklab, var(--art-accent) 52%, var(--art-paper));
  }
  .ch.slash {
    color: var(--art-accent);
    margin: 0 0.04em;
  }
  .deco {
    position: relative;
    flex: none;
    width: calc(var(--mark) * 1.3);
    height: calc(var(--mark) * 0.72);
  }
  .block {
    position: absolute;
    inset: 0 calc(var(--mark) * 0.3) 0 0;
    background: var(--art-accent);
    transition: background-color var(--poster-fade, 0.6s ease);
  }
  .block-mark {
    position: absolute;
    left: 6px;
    bottom: 2px;
    font-size: 11px;
    color: color-mix(in oklab, var(--art-accent) 35%, #fff);
  }
  .disc {
    position: absolute;
    right: 0;
    top: calc(var(--mark) * -0.08);
    width: calc(var(--mark) * 0.6);
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--art-accent2);
    transition: background-color var(--poster-fade, 0.6s ease);
  }

  /* ---------- greeting ---------- */
  .greet-row {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 4px 16px;
    min-width: 0;
  }
  .greet {
    margin: 0;
    font-family: var(--font-serif);
    font-size: clamp(28px, min(4.2vw, 6.5vh), 56px);
    font-weight: 400;
    line-height: 0.95;
    letter-spacing: -0.02em;
    color: var(--fg);
    white-space: nowrap;
  }
  .dot {
    color: var(--art-accent);
  }
  :global([data-theme='dark']) .dot {
    color: color-mix(in oklab, var(--art-accent) 60%, var(--fg));
  }
  .date {
    white-space: nowrap;
  }

  /* ---------- short windows: one slim line (<= ~44px, about 11-16% of the height) ---------- */
  @media (max-height: 599.98px) {
    .mast {
      --mark: 20px;
      display: flex;
      align-items: center;
      gap: 14px;
    }
    .mark-row {
      gap: 8px;
      padding-right: 14px;
      border-right: 1px solid var(--line-strong);
    }
    .wordmark {
      line-height: 1;
    }
    .deco {
      width: 22px;
      height: 14px;
    }
    .block {
      inset: 0 6px 0 0;
    }
    .block-mark {
      display: none;
    }
    .disc {
      width: 12px;
      top: -3px;
    }
    .greet-row {
      flex-wrap: nowrap;
      overflow: hidden;
    }
    .greet {
      font-size: clamp(22px, 6vh, 30px);
      line-height: 1.1;
    }
  }

  /* ---------- entrance: once, transform + opacity only ---------- */
  .wait .ch,
  .wait .e,
  .wait .deco {
    opacity: 0;
  }
  .entering .ch {
    animation: letter-rise 700ms var(--ease-out) backwards;
    animation-delay: calc(var(--i) * 30ms);
  }
  .entering .e {
    animation: fade-up 560ms var(--ease-out) 260ms backwards;
  }
  .entering .deco {
    animation: fade-in 800ms var(--ease-out) 120ms backwards;
  }
  @keyframes letter-rise {
    from {
      opacity: 0;
      transform: translateY(28%);
    }
  }
  @keyframes fade-up {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  @keyframes fade-in {
    from {
      opacity: 0;
    }
  }

  @media (max-width: 560px) {
    .date {
      display: none;
    }
  }
  @media (max-width: 400px) and (max-height: 599.98px) {
    .deco {
      display: none;
    }
  }
</style>
