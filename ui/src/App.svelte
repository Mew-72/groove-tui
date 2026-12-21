<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { cubicIn, cubicOut } from 'svelte/easing';
  import Overlays from './components/Overlays.svelte';
  import Splash, { type SplashStep } from './components/Splash.svelte';
  import { artPalette } from './lib/stores/palette.svelte';
  import Ambient from './components/now/Ambient.svelte';
  import TurntableStage from './components/turntable/TurntableStage.svelte';
  import SideNav from './components/nav/SideNav.svelte';
  import { miniHost } from './lib/mini/host.svelte';
  import { installShortcuts } from './lib/shortcuts';
  import { library } from './lib/stores/library.svelte';
  import { player } from './lib/stores/player.svelte';
  import { ui } from './lib/stores/ui.svelte';
  import Home from './pages/Home.svelte';
  import Library from './pages/Library.svelte';
  import NowPlaying from './pages/NowPlaying.svelte';
  import Settings from './pages/Settings.svelte';

  let searchInput: HTMLInputElement | undefined = $state();

  async function focusSearch() {
    ui.go('home');
    await tick();
    searchInput?.focus();
    searchInput?.select();
  }

  // Splash: tied to the local startup work only (deck + library). A failed step still counts as
  // finished so the splash never blocks the app (it also has its own ceiling). The restored
  // cover's palette gets at most PALETTE_WAIT_MS after the deck is up: it is a network image,
  // and the poster colours cross-fade in on their own if it lands later.
  const PALETTE_WAIT_MS = 300;
  let showSplash = $state(true);
  let deckDone = $state(false);
  let paletteWaited = $state(false);
  const splashSteps: SplashStep[] = $derived([
    { label: 'Warming up the deck', done: deckDone },
    { label: 'Pulling your crates', done: library.ready },
    { label: 'Reading the sleeve', done: deckDone && (artPalette.settled || paletteWaited) },
  ]);

  onMount(() => {
    const offUi = ui.init();
    let paletteTimer: ReturnType<typeof setTimeout> | undefined;
    player
      .init()
      .catch((error: unknown) => console.error('player init failed', error))
      .finally(() => {
        deckDone = true;
        paletteTimer = setTimeout(() => (paletteWaited = true), PALETTE_WAIT_MS);
      });
    const offLibrary = library.init();
    const offKeys = installShortcuts(() => void focusSearch());
    const offMini = miniHost.init();
    return () => {
      clearTimeout(paletteTimer);
      offUi();
      offKeys();
      offMini();
      offLibrary();
      player.dispose();
    };
  });

  // Page transitions: a gentle fade with a short slide (transform + opacity only); the slide
  // follows the page order. None under reduced motion.
  function pageIn(_node: Element) {
    const dy = 12 * ui.direction;
    return {
      delay: ui.reducedMotion ? 0 : 120,
      duration: ui.reducedMotion ? 0 : 420,
      easing: cubicOut,
      css: (t: number, u: number) => `opacity: ${t}; transform: translateY(${(u * dy).toFixed(2)}px)`,
    };
  }
  function pageOut(_node: Element) {
    const dy = -8 * ui.direction;
    return {
      duration: ui.reducedMotion ? 0 : 200,
      easing: cubicIn,
      css: (t: number, u: number) => `opacity: ${t}; transform: translateY(${(u * dy).toFixed(2)}px)`,
    };
  }
</script>

<div class="app" data-page={ui.page} style={artPalette.style}>
  <div class="backdrop" aria-hidden="true"></div>
  <!-- Cover-art colours behind the Now Playing page (below the turntable and the glass card). -->
  <div class="ambient-layer">
    <Ambient cover={ui.coverColors ? (player.track?.cover_url ?? null) : null} intensity={ui.page === 'now' ? 1 : 0} />
  </div>
  <TurntableStage />
  <main class="pages">
    {#key ui.page}
      <div class="page" in:pageIn out:pageOut>
        {#if ui.page === 'home'}
          <Home bind:searchInput />
        {:else if ui.page === 'now'}
          <NowPlaying />
        {:else if ui.page === 'library'}
          <Library />
        {:else}
          <!-- Settings: outside the Home / Now / Library order; Esc or Back returns. -->
          <Settings />
        {/if}
      </div>
    {/key}
  </main>
  <!-- The one navigation for every page: left rail (wide) or a Menu pill (narrow). -->
  <SideNav />
  <Overlays />
  <div class="sr-only" aria-live="polite" aria-atomic="true">{ui.announcement}</div>
  {#if showSplash}
    <Splash steps={splashSteps} ondone={() => (showSplash = false)} />
  {/if}
</div>

<style>
  /* Room every page leaves for SideNav: a 64px rail on the left (wide), or a 48px row at the
     top for the Menu pill (narrow). Pages use padding-left: var(--rail-w) and offset their top
     by var(--nav-top). */
  .app {
    --rail-w: 64px;
    --nav-top: 0px;
    position: relative;
    height: 100%;
    overflow: hidden;
  }
  @media (max-width: 899.98px) {
    .app {
      --rail-w: 0px;
      --nav-top: 48px;
    }
  }
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 0;
    background:
      radial-gradient(60% 50% at 50% 30%, var(--bg-glow-1), transparent 70%),
      radial-gradient(40% 40% at 85% 85%, var(--bg-glow-2), transparent 70%),
      radial-gradient(120% 90% at 50% 50%, transparent 55%, var(--bg-vignette) 100%),
      var(--bg);
    opacity: 0;
    transition: opacity var(--dur-4) var(--ease-out);
  }
  /* The Now Playing page gets the soft grey stage light; Home stays flat and editorial. */
  .app[data-page='now'] .backdrop {
    opacity: 1;
  }
  .ambient-layer {
    position: fixed;
    inset: 0;
    z-index: 0;
    pointer-events: none;
  }
  .pages {
    position: fixed;
    inset: 0;
    z-index: 2;
  }
  .page {
    position: absolute;
    inset: 0;
  }
</style>
