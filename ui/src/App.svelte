<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { cubicIn, cubicOut } from 'svelte/easing';
  import Overlays from './components/Overlays.svelte';
  import Ambient from './components/now/Ambient.svelte';
  import TurntableStage from './components/turntable/TurntableStage.svelte';
  import { miniHost } from './lib/mini/host.svelte';
  import { installShortcuts } from './lib/shortcuts';
  import { player } from './lib/stores/player.svelte';
  import { ui } from './lib/stores/ui.svelte';
  import Home from './pages/Home.svelte';
  import NowPlaying from './pages/NowPlaying.svelte';

  let searchInput: HTMLInputElement | undefined = $state();

  async function focusSearch() {
    ui.go('home');
    await tick();
    searchInput?.focus();
    searchInput?.select();
  }

  onMount(() => {
    const offUi = ui.init();
    void player.init();
    const offKeys = installShortcuts(() => void focusSearch());
    const offMini = miniHost.init();
    return () => {
      offUi();
      offKeys();
      offMini();
      player.dispose();
    };
  });

  // Page transitions: transform + opacity only. Direction follows the page order.
  function pageIn(_node: Element) {
    const dy = 28 * ui.direction;
    return {
      delay: ui.reducedMotion ? 0 : 140,
      duration: ui.reducedMotion ? 0 : 520,
      easing: cubicOut,
      css: (t: number, u: number) => `opacity: ${t}; transform: translateY(${(u * dy).toFixed(2)}px)`,
    };
  }
  function pageOut(_node: Element) {
    const dy = -20 * ui.direction;
    return {
      duration: ui.reducedMotion ? 0 : 240,
      easing: cubicIn,
      css: (t: number, u: number) => `opacity: ${t}; transform: translateY(${(u * dy).toFixed(2)}px)`,
    };
  }
</script>

<div class="app" data-page={ui.page}>
  <div class="backdrop" aria-hidden="true"></div>
  <!-- Cover-art colours behind the Now Playing page (below the turntable and the glass card). -->
  <div class="ambient-layer">
    <Ambient cover={player.track?.cover_url ?? null} intensity={ui.page === 'now' ? 1 : 0} />
  </div>
  <TurntableStage />
  <main class="pages">
    {#key ui.page}
      <div class="page" in:pageIn out:pageOut>
        {#if ui.page === 'home'}
          <Home bind:searchInput />
        {:else}
          <NowPlaying />
        {/if}
      </div>
    {/key}
  </main>
  <Overlays />
  <div class="sr-only" aria-live="polite" aria-atomic="true">{ui.announcement}</div>
</div>

<style>
  .app {
    position: relative;
    height: 100%;
    overflow: hidden;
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
