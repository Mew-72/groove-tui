<script lang="ts">
  import { cleanTitle } from '../lib/format';
  import { player } from '../lib/stores/player.svelte';
  import { search } from '../lib/stores/search.svelte';
  import { ui } from '../lib/stores/ui.svelte';
  import Icon from '../components/Icon.svelte';
  import PageDots from '../components/PageDots.svelte';
  import QueueDropdown from '../components/QueueDropdown.svelte';
  import MiniPlayerButton from '../components/MiniPlayerButton.svelte';
  import ShortcutsHelp from '../components/ShortcutsHelp.svelte';
  import ThemeButton from '../components/ThemeButton.svelte';
  import Results from '../components/home/Results.svelte';
  import SearchField from '../components/home/SearchField.svelte';
  import TogglePanel from '../components/home/TogglePanel.svelte';
  import TrackBar from '../components/home/TrackBar.svelte';
  import TurntableSlot from '../components/turntable/TurntableSlot.svelte';

  let { searchInput = $bindable() }: { searchInput?: HTMLInputElement } = $props();

  const hasResults = $derived(search.status !== 'idle');
  const canGoBack = $derived(hasResults || player.track !== null);

  function back() {
    if (hasResults) search.clear();
    else ui.go('now');
  }

  const caption = $derived(player.track ? cleanTitle(player.track.title) : 'Your playlist');
  const captionSource = $derived(
    player.track ? (player.track.from_youtube ? 'From YouTube.' : 'From YouTube Music.') : 'Nothing on the platter yet.',
  );
  const captionHint = $derived(
    player.status === 'playing'
      ? 'Press space to pause.'
      : player.status === 'loading'
        ? 'Dropping the needle…'
        : player.track
          ? 'Press space to play.'
          : 'Search for a song and pick one to start.',
  );
</script>

<div class="home">
  <div class="left">
    <header class="toprow">
      <span class="brand pixel" aria-label="Groove">Groove<span class="slash">/</span>33</span>
      <div class="tools">
        <MiniPlayerButton />
        <ShortcutsHelp />
        <ThemeButton />
      </div>
    </header>

    <h1 class="display">Your song<span class="dot">.</span></h1>

    <SearchField bind:input={searchInput} />

    <div class="controls">
      <TogglePanel />
      <div class="side">
        <div class="pills">
          <button class="pill" disabled={!canGoBack} onclick={back}>
            <Icon name="arrowLeft" size={14} /> Back
          </button>
          <button
            class="pill solid"
            aria-pressed={search.expanded}
            disabled={!search.hasMore && !search.expanded}
            onclick={() => (search.expanded = !search.expanded)}
          >
            {search.expanded ? 'Less' : 'More'}
          </button>
        </div>
        <QueueDropdown />
      </div>
    </div>

    <div class="results-scroll">
      <Results />
    </div>

    <TrackBar />
  </div>

  <div class="mid">
    <PageDots />
  </div>

  <div class="right">
    <div class="right-top">
      <span class="by">Side A · {player.backendKind === 'mock' ? 'Mock deck' : 'Live deck'}</span>
      <span class="tag">#NowSpinning</span>
    </div>
    <div class="slot">
      <TurntableSlot page="home" />
    </div>
    <div class="caption">
      <div class="caption-head">
        {#key caption}
          <h2 class="pixel cap-title">{caption}.</h2>
        {/key}
        <span class="cast" class:live={player.status === 'playing'}><Icon name="broadcast" size={26} /></span>
      </div>
      <p><span class="muted">{captionSource}</span> {captionHint}</p>
    </div>
  </div>
</div>

<style>
  .home {
    height: 100%;
    display: grid;
    grid-template-columns: minmax(360px, 1fr) 64px minmax(380px, 1.12fr);
    gap: 0 clamp(8px, 2vw, 32px);
    padding: clamp(24px, 4.5vh, 56px) clamp(24px, 4.5vw, 72px);
  }
  .left {
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
    max-width: 560px;
  }
  .toprow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: clamp(12px, 3vh, 36px);
  }
  .brand {
    font-size: 15px;
  }
  .slash {
    opacity: 0.35;
    margin: 0 2px;
  }
  .tools {
    display: flex;
    gap: 2px;
  }
  .display {
    margin: 0 0 clamp(4px, 1.5vh, 16px);
    font-size: clamp(54px, 6.4vw, 104px);
    font-weight: 500;
    letter-spacing: var(--tracking-display);
    line-height: 0.88;
  }
  .dot {
    opacity: 0.3;
  }
  .controls {
    display: flex;
    gap: 22px;
    align-items: flex-start;
    margin: clamp(14px, 3vh, 28px) 0 clamp(10px, 2vh, 20px);
  }
  .side {
    display: grid;
    gap: 14px;
    padding-top: 6px;
  }
  .pills {
    display: flex;
    gap: 6px;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 18px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--pill-line);
    color: var(--pill-fg);
    font-size: 13px;
    font-weight: 500;
    transition:
      transform var(--dur-2) var(--ease-spring),
      opacity var(--dur-2);
  }
  .pill.solid {
    background: var(--pill-solid-bg);
    color: var(--pill-solid-fg);
    border-color: var(--pill-solid-bg);
  }
  .pill:hover:not(:disabled) {
    transform: translateY(-2px);
  }
  .pill:active:not(:disabled) {
    transform: scale(0.95);
  }
  .pill:disabled {
    opacity: 0.35;
  }
  .pill:focus-visible {
    border-radius: var(--radius-pill);
  }
  .results-scroll {
    flex: 1;
    min-height: 120px;
    overflow-y: auto;
    overflow-x: hidden;
    margin: 0 -8px 16px;
    padding: 4px 8px 12px;
    mask-image: linear-gradient(180deg, transparent 0, #000 10px, #000 calc(100% - 24px), transparent 100%);
  }
  .mid {
    display: grid;
    place-items: center;
  }
  .right {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .right-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 18px;
  }
  .by {
    font-size: 11px;
    color: var(--fg-muted);
  }
  .tag {
    display: inline-flex;
    align-items: center;
    height: 26px;
    padding: 0 14px;
    border-radius: var(--radius-xs);
    background: var(--panel);
    color: var(--panel-fg);
    font-size: 11px;
    box-shadow: inset 0 -2px 0 rgba(255, 255, 255, 0.15);
  }
  .slot {
    flex: 1;
    min-height: 200px;
  }
  .caption {
    margin-top: 22px;
  }
  .caption-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .cap-title {
    margin: 0;
    font-size: clamp(18px, 1.9vw, 26px);
    line-height: 1.1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    animation: cap-in var(--dur-3) var(--ease-out) both;
  }
  .cast {
    flex: none;
    opacity: 0.5;
    transition: opacity var(--dur-3);
  }
  .cast.live {
    opacity: 1;
    animation: pulse 1.6s ease-in-out infinite;
  }
  .caption p {
    margin: 10px 0 0;
    max-width: 46ch;
    font-size: 14.5px;
    line-height: 1.5;
  }
  .muted {
    color: var(--fg-faint);
  }
  @keyframes cap-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  @keyframes pulse {
    50% {
      transform: scale(0.92);
      opacity: 0.6;
    }
  }
  @media (max-width: 980px) {
    .home {
      grid-template-columns: minmax(320px, 1fr) 44px minmax(260px, 0.8fr);
    }
  }
</style>
