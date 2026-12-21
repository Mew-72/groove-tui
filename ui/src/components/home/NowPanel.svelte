<script lang="ts">
  /**
   * The fixed right column of Home on wide windows (>= 1000px): "Now spinning". The current
   * cover as a sleeve with its record slid out (spinning at 33⅓ rpm while playing), title and
   * artist, play/pause + next, and the next three queue rows; the queue dropdown sits in its
   * head. With nothing loaded it offers "Pick up where you left off" (the last played song) and
   * the Quick picks radio, so the column is never empty. It never scrolls: rows that do not fit
   * the height are dropped by container queries.
   */
  import { cleanTitle } from '../../lib/format';
  import { feed } from '../../lib/stores/feed.svelte';
  import { library } from '../../lib/stores/library.svelte';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import type { Track } from '../../lib/ipc';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import { RPM_SECONDS } from './poster';
  import { displayTitle } from './track-actions';

  let { onsearch }: { onsearch?: () => void } = $props();

  const track = $derived(player.track);
  const live = $derived(player.status === 'playing');
  const spin = $derived(track !== null && !ui.reducedMotion);
  const upNext = $derived(player.queue.slice(0, 3));
  const last = $derived<Track | null>(library.recent[0]?.track ?? null);
  const picks = $derived(feed.picks.data.slice(0, 3));
  const picksSeed = $derived(feed.picks.seed ? displayTitle(feed.picks.seed) : '');
  const stateLabel = $derived(
    player.status === 'playing' ? 'Now spinning' : player.status === 'loading' ? 'Dropping the needle' : track ? 'Paused' : 'Turntable idle',
  );

  function openHero() {
    if (track) ui.go('now');
    else if (last) void player.play(last);
    else onsearch?.();
  }
</script>

<aside class="np" aria-label="Now spinning">
  <header class="head">
    <span class="poster-label state">
      <span class="led" class:on={live} aria-hidden="true"></span>{stateLabel}
    </span>
  </header>

  <div class="top">
    <button
      class="hero"
      class:live
      onclick={openHero}
      aria-label={track ? `Open the player: ${cleanTitle(track.title)}` : last ? `Play ${cleanTitle(last.title)} again` : 'Search for a song'}
      title={track ? 'Open the player' : last ? 'Play it again' : 'Search for a song'}
    >
      {#key track?.id ?? 'idle'}
        <span class="rec-slide" class:enter={!ui.reducedMotion} aria-hidden="true">
          <span class="rec-spin" class:spin class:paused={!live} style:--rpm="{RPM_SECONDS}s">
            <span class="grooves"></span>
            <span class="label">
              {#if track}
                <Cover url={track.cover_url} cssPx={120}><span class="label-brand pixel">33</span></Cover>
              {:else}
                <span class="label-brand pixel">33</span>
              {/if}
            </span>
            <span class="hole"></span>
          </span>
          <span class="sheen"></span>
        </span>
      {/key}
      <span class="sleeve" aria-hidden="true">
        {#if track}
          <Cover url={track.cover_url} cssPx={400} eager>
            <span class="sleeve-brand"><span class="pixel">Groove/33</span></span>
          </Cover>
        {:else}
          <span class="sleeve-brand">
            <span class="sb-stripes"></span>
            <span class="pixel sb-mark">Groove<span class="slash">/</span>33</span>
            <span class="sb-foot">Long play · 33⅓</span>
          </span>
        {/if}
        <span class="sleeve-edge"></span>
      </span>
    </button>

    <div class="meta">
      {#if track}
        <span class="poster-label">A1 · {track.from_youtube ? 'YouTube' : 'YouTube Music'}</span>
        <p class="title">{cleanTitle(track.title)}<span class="stop">.</span></p>
        <p class="artist">{track.artists || 'Unknown artist'}</p>
        <div class="controls">
          <button
            class="ctl main"
            onclick={() => void player.togglePlay()}
            aria-label={live ? 'Pause' : 'Play'}
            title={live ? 'Pause (Space)' : 'Play (Space)'}
          >
            <Icon name={live ? 'pause' : 'play'} size={18} />
          </button>
          <button
            class="ctl"
            onclick={() => void player.next()}
            disabled={player.queue.length === 0}
            aria-label="Next song"
            title="Next"
          >
            <Icon name="next" size={16} />
          </button>
          <button class="ctl" onclick={() => ui.go('now')} aria-label="Open the player" title="Open the player">
            <Icon name="expand" size={15} />
          </button>
        </div>
      {:else if last}
        <span class="poster-label">Pick up where you left off</span>
        <p class="title">{cleanTitle(last.title)}<span class="stop">.</span></p>
        <p class="artist">{last.artists || 'Unknown artist'}</p>
        <div class="controls">
          <button class="go" onclick={() => void player.play(last)}>
            <Icon name="play" size={15} /> Play it again
          </button>
        </div>
      {:else}
        <span class="poster-label">Standing by</span>
        <p class="title">Nothing on the deck<span class="stop">.</span></p>
        <p class="artist">Search a song, or press play on a chart.</p>
        {#if onsearch}
          <div class="controls">
            <button class="go" onclick={onsearch}><Icon name="search" size={15} /> Search a song</button>
          </div>
        {/if}
      {/if}
    </div>
  </div>

  <section class="list" aria-labelledby="np-list-title">
    {#if track || picks.length === 0}
      <h2 class="list-head" id="np-list-title">
        <span class="poster-label">Up next</span>
        {#if player.queue.length > 3}<span class="poster-label more">+{player.queue.length - 3} more</span>{/if}
      </h2>
      {#if upNext.length > 0}
        <ol class="rows">
          {#each upNext as t, i (t.id + '|' + i)}
            <li class="row-item">
              <button class="row" onclick={() => void player.playFromQueue(i)} title="Play now">
                <span class="no">{String(i + 1).padStart(2, '0')}</span>
                <span class="thumb"><Cover url={t.cover_url} cssPx={40}><span class="pixel thumb-fb">33</span></Cover></span>
                <span class="row-text">
                  <span class="row-title">{cleanTitle(t.title)}</span>
                  <span class="row-sub">{t.artists}</span>
                </span>
              </button>
            </li>
          {/each}
        </ol>
      {:else}
        <p class="empty">Queue is empty. Use <Icon name="plus" size={12} /> on a song to add one.</p>
      {/if}
    {:else}
      <h2 class="list-head" id="np-list-title">
        <span class="poster-label">Quick picks{picksSeed ? ` · from ${picksSeed}` : ''}</span>
        <button class="all" onclick={() => void player.playAll(feed.picks.data)}>
          <Icon name="play" size={12} /> Play all
        </button>
      </h2>
      <ol class="rows">
        {#each picks as t, i (t.id)}
          <li class="row-item">
            <button class="row" onclick={() => void player.playAll(feed.picks.data, i)} title="Play">
              <span class="no">{String(i + 1).padStart(2, '0')}</span>
              <span class="thumb"><Cover url={t.cover_url} cssPx={40}><span class="pixel thumb-fb">33</span></Cover></span>
              <span class="row-text">
                <span class="row-title">{cleanTitle(t.title)}</span>
                <span class="row-sub">{t.artists}</span>
              </span>
            </button>
          </li>
        {/each}
      </ol>
    {/if}
  </section>
</aside>

<style>
  .np {
    container: np / size;
    position: relative;
    height: 100%;
    min-height: 0;
    box-sizing: border-box;
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr) auto;
    grid-template-areas: 'head' 'top' '.' 'list';
    gap: clamp(10px, 2.4vh, 22px);
    padding: clamp(10px, 2.4vh, 22px) clamp(16px, 1.6vw, 28px);
    background: color-mix(in oklab, var(--art-paper) 88%, var(--art-accent2));
    border-left: 1px solid color-mix(in oklab, var(--fg) 12%, transparent);
    transition: background-color var(--poster-fade, 0.6s ease);
    --acc: var(--art-accent, #3b1f6e);
    --acc2: var(--art-accent2, #c4a0e8);
  }
  :global([data-theme='dark']) .np {
    background: color-mix(in oklab, var(--art-paper) 92%, #fff);
  }

  /* ---------- head ---------- */
  .head {
    grid-area: head;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
    color: var(--fg);
  }
  .state {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }
  .led {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--fg-faint);
  }
  .led.on {
    background: var(--led);
    animation: led 1.8s ease-in-out infinite;
  }

  /* ---------- sleeve + record (from the old poster stage) ---------- */
  .top {
    grid-area: top;
    --art: min(64cqw, 44cqh, 360px);
    display: grid;
    gap: clamp(12px, 2.4cqh, 20px);
    min-width: 0;
  }
  .hero {
    position: relative;
    width: calc(var(--art) * 1.4);
    height: var(--art);
    padding: 0;
    cursor: pointer;
  }
  .hero:focus-visible {
    outline-offset: 6px;
  }
  .rec-slide {
    position: absolute;
    left: 2%;
    top: 2%;
    width: calc(var(--art) * 0.96);
    height: calc(var(--art) * 0.96);
    border-radius: 50%;
    transform: translateX(40%);
    transition: transform var(--dur-4) var(--ease-out);
  }
  .rec-slide.enter {
    animation: rec-out 1100ms var(--ease-out) 120ms backwards;
  }
  .rec-spin {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background:
      radial-gradient(circle, transparent 0 34%, rgba(255, 255, 255, 0.05) 34.5% 35%, transparent 35.5%),
      repeating-radial-gradient(circle, #121214 0 1.2px, #1c1c1f 1.4px 2.8px),
      #141416;
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.06) inset,
      0 20px 50px -24px rgba(0, 0, 0, 0.7);
  }
  .rec-spin.spin {
    animation: spin var(--rpm) linear infinite;
  }
  .rec-spin.spin.paused {
    animation-play-state: paused;
  }
  .grooves {
    position: absolute;
    inset: 6%;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.07);
  }
  .label {
    position: absolute;
    inset: 32%;
    border-radius: 50%;
    overflow: hidden;
    background: var(--acc);
    display: grid;
    place-items: center;
  }
  .label :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .label-brand {
    font-size: 12px;
    color: color-mix(in oklab, var(--acc) 30%, #fff);
  }
  .hole {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 4%;
    height: 4%;
    margin: -2% 0 0 -2%;
    border-radius: 50%;
    background: var(--art-paper, var(--bg));
  }
  .sheen {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: conic-gradient(
      from 20deg,
      transparent 0 10%,
      rgba(255, 255, 255, 0.1) 14%,
      transparent 22% 58%,
      rgba(255, 255, 255, 0.07) 62%,
      transparent 70%
    );
    pointer-events: none;
  }
  .sleeve {
    position: absolute;
    left: 0;
    top: 0;
    width: var(--art);
    height: var(--art);
    overflow: hidden;
    background: var(--acc);
    box-shadow:
      0 0 0 1px color-mix(in oklab, var(--fg) 12%, transparent),
      0 24px 60px -30px rgba(0, 0, 0, 0.55);
    transition: transform var(--dur-3) var(--ease-out);
  }
  .sleeve :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .sleeve-edge {
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.12), transparent 4%, transparent 96%, rgba(0, 0, 0, 0.18));
    pointer-events: none;
  }
  .sleeve-brand {
    position: absolute;
    inset: 0;
    display: grid;
    align-content: space-between;
    padding: 9%;
    background: var(--acc);
    color: color-mix(in oklab, var(--acc) 12%, #fff);
  }
  .sb-stripes {
    position: absolute;
    left: 0;
    right: 0;
    top: 46%;
    height: 22%;
    background: repeating-linear-gradient(180deg, var(--acc2) 0 6px, transparent 6px 12px);
    opacity: 0.85;
  }
  .sb-mark {
    position: relative;
    font-size: clamp(12px, 5cqw, 22px);
  }
  .slash {
    opacity: 0.5;
  }
  .sb-foot {
    position: relative;
    align-self: end;
    font-size: 10px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
  }
  @media (hover: hover) and (pointer: fine) {
    .hero:hover .rec-slide {
      transform: translateX(50%);
    }
    .hero:hover .sleeve {
      transform: translateY(-2px);
    }
  }
  .hero:active .sleeve {
    transform: scale(0.985);
  }

  /* ---------- title, artist, controls ---------- */
  .meta {
    display: grid;
    align-content: start;
    gap: 4px;
    min-width: 0;
  }
  .title {
    margin: 2px 0 0;
    font-family: var(--font-serif);
    font-size: clamp(20px, 7cqw, 30px);
    line-height: 1.05;
    letter-spacing: -0.01em;
    color: var(--fg);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .stop {
    color: var(--acc);
  }
  .artist {
    margin: 0;
    font-size: 13px;
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 8px;
  }
  .ctl {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid var(--pill-line);
    color: var(--fg);
    transition: transform var(--dur-1) var(--ease-out);
  }
  .ctl.main {
    width: 42px;
    height: 42px;
    border: 0;
    background: var(--pill-solid-bg);
    color: var(--pill-solid-fg);
  }
  .ctl:disabled {
    opacity: 0.35;
  }
  .go,
  .all {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 14px;
    background: var(--pill-solid-bg);
    color: var(--pill-solid-fg);
    font-size: 13px;
    font-weight: 500;
    transition: transform var(--dur-1) var(--ease-out);
  }
  .all {
    height: 26px;
    padding: 0 10px;
    gap: 5px;
    font-size: 11.5px;
  }
  @media (hover: hover) and (pointer: fine) {
    .ctl:hover:not(:disabled),
    .go:hover,
    .all:hover {
      transform: translateY(-1px);
    }
  }
  .ctl:active:not(:disabled),
  .go:active,
  .all:active {
    transform: translateY(1px) scale(0.985);
  }

  /* ---------- up next / quick picks ---------- */
  .list {
    grid-area: list;
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .list-head {
    margin: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--line-strong);
    font: inherit;
    min-width: 0;
  }
  .list-head > .poster-label:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .more {
    flex: none;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
  }
  .row {
    display: grid;
    grid-template-columns: 22px 40px minmax(0, 1fr);
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 4px 0;
    text-align: left;
    color: var(--fg);
    transition: transform var(--dur-1) var(--ease-out);
  }
  @media (hover: hover) and (pointer: fine) {
    .row:hover {
      transform: translateX(2px);
    }
  }
  .no {
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    color: var(--fg-faint);
  }
  .thumb {
    width: 40px;
    height: 40px;
    overflow: hidden;
    background: var(--acc2);
  }
  .thumb :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .thumb-fb {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    font-size: 11px;
    color: var(--acc);
  }
  .row-text {
    display: grid;
    min-width: 0;
  }
  .row-title,
  .row-sub {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .row-title {
    font-size: 13.5px;
    font-weight: 500;
  }
  .row-sub {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .empty {
    margin: 0;
    font-size: 13px;
    color: var(--fg-muted);
  }
  .empty :global(svg) {
    display: inline-block;
    vertical-align: -2px;
  }

  /* ---------- short column: sleeve beside the text, fewer rows ---------- */
  @container np (max-height: 620px) {
    .top {
      --art: min(34cqh, 30cqw, 220px);
      grid-template-columns: auto minmax(0, 1fr);
      align-items: center;
    }
    .title {
      font-size: clamp(18px, 5.4cqw, 24px);
    }
  }
  @container np (max-height: 420px) {
    .row-item:nth-child(n + 3) {
      display: none;
    }
    .controls {
      margin-top: 4px;
    }
  }
  @container np (max-height: 330px) {
    .list {
      display: none;
    }
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes led {
    50% {
      opacity: 0.35;
    }
  }
  @keyframes rec-out {
    from {
      transform: translateX(0) rotate(-40deg);
    }
  }
  :global([data-motion='reduced']) .led.on,
  :global([data-motion='reduced']) .rec-slide {
    animation: none;
  }
</style>
