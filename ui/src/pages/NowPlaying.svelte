<script lang="ts">
  import { cleanTitle } from '../lib/format';
  import { player } from '../lib/stores/player.svelte';
  import { lyricsStore } from '../lib/stores/lyrics.svelte';
  import { ui } from '../lib/stores/ui.svelte';
  import Icon from '../components/Icon.svelte';
  import PageDots from '../components/PageDots.svelte';
  import QueueDropdown from '../components/QueueDropdown.svelte';
  import ShortcutsHelp from '../components/ShortcutsHelp.svelte';
  import ThemeButton from '../components/ThemeButton.svelte';
  import LyricsPanel from '../components/now/LyricsPanel.svelte';
  import LyricsToggle from '../components/now/LyricsToggle.svelte';
  import TrackFeature from '../components/now/TrackFeature.svelte';
  import PlayerCard from '../components/player/PlayerCard.svelte';
  import Waveform from '../components/player/Waveform.svelte';
  import TurntableSlot from '../components/turntable/TurntableSlot.svelte';

  // Fetch lyrics for the current track while the panel is open.
  $effect(() => {
    if (lyricsStore.open) void lyricsStore.load(player.track);
  });

  const d = $derived(ui.reducedMotion ? 0 : 1);
  const track = $derived(player.track);
  const statusWord = $derived(
    player.status === 'playing'
      ? 'Now playing'
      : player.status === 'paused'
        ? 'Paused'
        : player.status === 'loading'
          ? 'Cueing up'
          : player.status === 'error'
            ? 'Stopped'
            : track
              ? 'Finished'
              : 'Ready',
  );
  let coverFailed = $state(false);
  $effect(() => {
    void track?.id;
    coverFailed = false;
  });
</script>

<!--
  Layout: one measurement, --h (the deck height), drives everything.
  - The turntable tile is exactly --h tall at the artwork's 8:7 aspect.
  - The panel is the same height and lines up with the plinth's top, bottom and corner radius.
  - The header spans exactly the deck width, so its edges line up with both tiles.
-->
<div class="now">
  <div class="dots"><PageDots /></div>

  <div class="area">
    <div class="deck" class:lyrics-on={lyricsStore.open}>
      <header class="top">
        <button class="pill" onclick={() => ui.go('home')}>
          <Icon name="search" size={15} /> Search
        </button>
        <span class="kicker pixel" aria-hidden="true">Now spinning</span>
        <div class="tools">
          <QueueDropdown align="right" />
          <ShortcutsHelp />
          <ThemeButton />
        </div>
      </header>

      <h1 class="sr-only">Now playing</h1>

      <div class="slot"><TurntableSlot page="now" /></div>

      <section class="panel" aria-label="Player">
        <div class="panel-head">
          {#if lyricsStore.open && track}
            {#key track.id}
              <div class="now-line">
                <span class="thumb">
                  {#if track.cover_url && !coverFailed}
                    <img src={track.cover_url} alt="" onerror={() => (coverFailed = true)} />
                  {:else}
                    <Icon name="note" size={16} />
                  {/if}
                </span>
                <span class="now-text">
                  <span class="now-title" title={track.title}>{cleanTitle(track.title)}</span>
                  <span class="now-artist">{track.artists || 'Unknown artist'}</span>
                </span>
              </div>
            {/key}
          {:else}
            <p class="label pixel" class:live={player.status === 'playing'}>
              <span class="led" aria-hidden="true"></span>{lyricsStore.open ? 'Lyrics' : statusWord}
            </p>
          {/if}
          <div class="head-tools">
            <span class="wave" title="Output level"><Waveform size={18} /></span>
            <LyricsToggle />
          </div>
        </div>

        <div class="panel-body">
          {#key lyricsStore.open}
            <div class="swap" style:--d={d}>
              {#if lyricsStore.open}
                <LyricsPanel />
              {:else}
                <TrackFeature />
              {/if}
            </div>
          {/key}
        </div>

        <div class="panel-foot">
          <PlayerCard />
        </div>
      </section>
    </div>
  </div>
</div>

<style>
  .now {
    /* Symmetric gutters: the page dots get the same room on the left as the right margin. */
    --gutter: clamp(56px, 6vw, 96px);
    --gap: clamp(20px, 2.4vw, 36px);
    --head: 56px;
    position: relative;
    height: 100%;
    padding: 18px var(--gutter) clamp(18px, 3.5vh, 36px);
    box-sizing: border-box;
  }
  .dots {
    position: absolute;
    left: calc(var(--gutter) / 2 - 15px);
    top: 50%;
    transform: translateY(-50%);
  }
  .area {
    height: 100%;
    container-type: size;
    display: grid;
    place-items: center;
  }

  .deck {
    /* Deck height: fill the height, but never let the turntable take more than ~55% of the width. */
    --ratio: 1.142857; /* 640 / 560 */
    --h: min(100cqh - var(--head), 100cqw * 0.55 / var(--ratio), 820px);
    /* Panel width is a fixed proportion of the height, so the pair always reads as a set. */
    --panel-w: max(360px, min(var(--h) * 0.92, 100cqw - var(--h) * var(--ratio) - var(--gap)));
    /* Plinth geometry inside the 640x560 artwork, scaled to --h. */
    --plinth-top: calc(var(--h) * 8 / 560);
    --plinth-bottom: calc(var(--h) * 16 / 560);
    --plinth-x: calc(var(--h) * 10 / 560);
    --plinth-radius: calc(var(--h) * 30 / 560);
    --pad: clamp(20px, calc(var(--h) * 0.045), 32px);

    display: grid;
    grid-template-columns: calc(var(--h) * var(--ratio)) var(--panel-w);
    grid-template-rows: var(--head) var(--h);
    column-gap: var(--gap);
    /* The artwork has a transparent margin around the plinth. Let the left one bleed into the
       gutter so the visible plinth edge and the panel edge sit at equal distances from the window. */
    margin-left: calc(-1 * var(--plinth-x));
  }

  /* ---- header: same width as the deck ---- */
  .top {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    align-self: start;
    height: 40px;
    /* Start at the visible plinth edge, end at the panel edge. */
    padding-left: var(--plinth-x);
  }
  .tools {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 4px;
    margin-right: -6px;
  }
  .kicker {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .pill {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 16px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--pill-line);
    font-size: 13px;
    font-weight: 500;
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .pill:hover {
    transform: translateY(-2px);
  }
  .pill:active {
    transform: scale(0.95);
  }
  .pill:focus-visible {
    border-radius: var(--radius-pill);
  }

  /* ---- left tile ---- */
  .slot {
    width: 100%;
    height: 100%;
  }

  /* ---- right tile: the glass (the only backdrop-filter in the app) ---- */
  .panel {
    margin: var(--plinth-top) 0 var(--plinth-bottom);
    min-height: 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    border-radius: var(--plinth-radius);
    background: var(--glass-bg);
    border: 1px solid var(--glass-line);
    box-shadow:
      inset 0 1px 0 var(--glass-highlight),
      var(--glass-shadow);
    backdrop-filter: blur(var(--glass-blur)) saturate(1.5);
    -webkit-backdrop-filter: blur(var(--glass-blur)) saturate(1.5);
    overflow: hidden;
  }
  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    height: 72px;
    padding: 0 var(--pad);
    border-bottom: 1px solid var(--line);
  }
  .label {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .led {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--fg-faint);
  }
  .live .led {
    background: var(--led);
    animation: blink 1.6s ease-in-out infinite;
  }
  @keyframes blink {
    50% {
      opacity: 0.35;
    }
  }
  .now-line {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    animation: fade-up var(--dur-3) var(--ease-out) both;
  }
  .thumb {
    flex: none;
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: var(--radius-xs);
    overflow: hidden;
    background: var(--surface-hover);
    color: var(--fg-muted);
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .now-text {
    display: grid;
    min-width: 0;
    line-height: 1.25;
  }
  .now-title {
    font-size: 15px;
    font-weight: 650;
    letter-spacing: -0.015em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .now-artist {
    font-size: 13px;
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .head-tools {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  .wave {
    color: var(--fg-muted);
  }

  /* Size container: the lyrics and track view scale to the space they actually get. */
  .panel-body {
    container-type: size;
    min-height: 0;
    display: grid;
    padding: var(--pad) var(--pad) 0;
  }
  .swap {
    grid-area: 1 / 1;
    min-height: 0;
    overflow: hidden;
    animation: fade-up calc(var(--d) * 520ms) var(--ease-out) both;
  }
  .panel-foot {
    container-type: inline-size;
    padding: var(--space-5) var(--pad) var(--pad);
    border-top: 1px solid var(--line);
  }

  @keyframes fade-up {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
  }

  /* Tall or narrow windows: stack the tiles and share the width instead. */
  @container (aspect-ratio < 1.45) {
    .deck {
      --h: min((100cqh - var(--head) - var(--gap)) * 0.42, 100cqw / var(--ratio));
      --panel-w: calc(var(--h) * var(--ratio));
      grid-template-columns: var(--panel-w);
      grid-template-rows: var(--head) var(--h) minmax(0, calc(100cqh - var(--head) - var(--h) - var(--gap)));
      row-gap: var(--gap);
    }
    .deck {
      margin-left: 0;
    }
    .top {
      grid-column: 1;
      grid-template-columns: auto 1fr;
      padding: 0 var(--plinth-x);
    }
    .kicker {
      display: none;
    }
    /* Same width and corner radius as the plinth above it. */
    .panel {
      margin: 0 var(--plinth-x);
      border-radius: var(--plinth-radius);
    }
  }
</style>
