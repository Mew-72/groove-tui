<script lang="ts">
  /**
   * The Home feed, top to bottom: quick-access tiles, Jump back in, Quick picks, Mixes, Your
   * playlists, Because you listened to, New releases, Top charts. Personal shelves come from the
   * library store; the rest from the feed store (fetched by Home). A shelf with nothing to show
   * hides itself; with no history at all a first-run card leads and the public shelves follow.
   */
  import { chunk, dedupeTracks, isFirstRun, mixSeeds, primaryArtist, quickAccess, shelfId } from '../../lib/feed-build';
  import { feed } from '../../lib/stores/feed.svelte';
  import { library } from '../../lib/stores/library.svelte';
  import Icon from '../Icon.svelte';
  import AlbumCard from './AlbumCard.svelte';
  import MixCard from './MixCard.svelte';
  import PickRow from './PickRow.svelte';
  import PlaylistCard from './PlaylistCard.svelte';
  import QuickTile from './QuickTile.svelte';
  import Shelf from './Shelf.svelte';
  import SongCard from './SongCard.svelte';
  import { displayTitle } from './track-actions';

  let { onsearch }: { onsearch?: () => void } = $props();

  const ready = $derived(library.ready);
  const firstRun = $derived(ready && isFirstRun(library.liked, library.playlists, library.recent));
  const quick = $derived(quickAccess(library.liked, library.playlists, library.recent));
  const recent = $derived(dedupeTracks(library.recent.map((e) => e.track)).slice(0, 24));
  const mixes = $derived(mixSeeds(library.recent, library.liked, 6));
  const playlists = $derived(
    [...library.playlists].filter((p) => p.tracks.length > 0).sort((a, b) => b.updated_at - a.updated_at),
  );
  const picks = $derived(chunk(feed.picks.data.slice(0, 20), 4));
  const because = $derived(feed.because.data.slice(0, 20));
  const becauseArtist = $derived(feed.because.seed ? primaryArtist(feed.because.seed.artists) || displayTitle(feed.because.seed) : '');
  const charts = $derived(chunk(feed.charts.data.slice(0, 20), 4));
  const releases = $derived(feed.releases.data.slice(0, 20));
  const radioShown = (s: typeof feed.picks) => s.seed !== null && s.status !== 'idle';
  const updated = $derived(
    feed.charts.at > 0 ? new Date(feed.charts.at).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }) : null,
  );
</script>

<div class="feed">
  {#if firstRun}
    <section class="first" aria-labelledby="first-title">
      <span class="first-block" aria-hidden="true"><span class="pixel">33</span></span>
      <div class="first-text">
        <span class="poster-label">First crate</span>
        <h2 class="first-title" id="first-title">Start your first crate<span class="dot">.</span></h2>
        <p>
          Search for a song you love, or press play on a chart below. Groove builds your mixes and quick picks from
          what you play and like.
        </p>
        {#if onsearch}
          <button class="first-go" onclick={onsearch}><Icon name="search" size={16} /> Search a song</button>
        {/if}
      </div>
    </section>
  {/if}

  {#if quick.length > 0}
    <Shelf id={shelfId('quick')} title="Your corner" label="Quick access" count={quick.length} layout="grid" skeleton="tile">
      {#each quick as item (item.key)}
        <QuickTile {item} />
      {/each}
    </Shelf>
  {/if}

  {#if recent.length > 0}
    <Shelf id={shelfId('recent')} title="Jump back in" label="Recently played" count={recent.length}>
      {#each recent as track, i (track.id)}
        <SongCard {track} eager={i < 6} />
      {/each}
    </Shelf>
  {/if}

  {#if radioShown(feed.picks)}
    <Shelf
      id={shelfId('picks')}
      title="Quick picks"
      label={feed.picks.seed ? `Radio · from ${displayTitle(feed.picks.seed)}` : 'Radio'}
      count={feed.picks.data.length}
      status={feed.picks.status}
      error={feed.picks.error}
      onretry={() => void feed.retry('picks')}
      skeleton="row"
      col="min(340px, 82vw)"
    >
      {#each picks as column, c (c)}
        <div class="column">
          {#each column as track (track.id)}
            <PickRow {track} />
          {/each}
        </div>
      {/each}
    </Shelf>
  {/if}

  {#if mixes.length > 0}
    <Shelf id={shelfId('mixes')} title="Mixed for you" label="Mixes · {mixes.length}" count={mixes.length} col="clamp(168px, 18vw, 220px)">
      {#each mixes as mix, i (mix.key)}
        <MixCard {mix} index={i} />
      {/each}
    </Shelf>
  {/if}

  {#if playlists.length > 0}
    <Shelf id={shelfId('playlists')} title="Your playlists" label="Library · {playlists.length}" count={playlists.length}>
      {#each playlists as playlist (playlist.id)}
        <PlaylistCard {playlist} />
      {/each}
    </Shelf>
  {/if}

  {#if radioShown(feed.because)}
    <Shelf
      id={shelfId('because')}
      title="Because you listened to {becauseArtist}"
      label="Radio · more like it"
      count={because.length}
      status={feed.because.status}
      error={feed.because.error}
      onretry={() => void feed.retry('because')}
    >
      {#each because as track (track.id)}
        <SongCard {track} />
      {/each}
    </Shelf>
  {/if}

  <Shelf
    id={shelfId('releases')}
    title="New releases"
    label="Albums & singles"
    count={releases.length}
    status={feed.releases.status}
    error={feed.releases.error}
    onretry={() => void feed.retry('releases')}
  >
    {#each releases as album, i (album.id)}
      <AlbumCard {album} eager={firstRun && i < 6} />
    {/each}
  </Shelf>

  <Shelf
    id={shelfId('charts')}
    title="Top charts"
    label="Top songs this week"
    count={feed.charts.data.length}
    status={feed.charts.status}
    error={feed.charts.error}
    onretry={() => void feed.retry('charts')}
    skeleton="row"
    col="min(340px, 82vw)"
  >
    {#each charts as column, c (c)}
      <div class="column">
        {#each column as track, r (track.id)}
          <PickRow {track} rank={c * 4 + r + 1} />
        {/each}
      </div>
    {/each}
  </Shelf>

  <footer class="foot">
    <span class="poster-label">
      {updated ? `Feed updated ${updated}` : 'Feed from YouTube Music'} · Groove/33
    </span>
    <button class="refresh" class:busy={feed.busy} disabled={feed.busy} onclick={() => void feed.refresh()}>
      <span class="spin"><Icon name="retry" size={14} /></span>
      {feed.busy ? 'Refreshing…' : 'Refresh feed'}
    </button>
  </footer>
</div>

<style>
  .feed {
    display: grid;
    gap: clamp(28px, 4.5vh, 44px);
    min-width: 0;
  }
  .column {
    display: grid;
    align-content: start;
    min-width: 0;
  }

  /* ---------- first run ---------- */
  .first {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    padding: 0 12px 12px 0;
  }
  .first-block {
    position: absolute;
    inset: 12px 0 0 12px;
    background: var(--art-accent);
  }
  .first-block .pixel {
    position: absolute;
    right: 8px;
    bottom: -3px;
    font-size: 12px;
    color: color-mix(in oklab, var(--art-accent) 35%, #fff);
  }
  .first-text {
    position: relative;
    display: grid;
    gap: 8px;
    justify-items: start;
    max-width: 100%;
    padding: clamp(16px, 3vh, 28px) clamp(16px, 2.4vw, 32px);
    background: var(--sheet-bg, var(--art-paper));
    --fg: #16131b;
    --fg-muted: rgba(22, 19, 27, 0.72);
    --bg: var(--sheet-bg);
    color: var(--fg);
  }
  .first-title {
    margin: 0;
    font-family: var(--font-serif);
    font-size: clamp(30px, 4vw, 52px);
    font-weight: 400;
    line-height: 0.98;
    letter-spacing: -0.02em;
  }
  .dot {
    color: var(--art-accent);
  }
  .first p {
    margin: 0;
    max-width: 52ch;
    font-size: 14px;
    color: var(--fg-muted);
  }
  .first-go {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    margin-top: 6px;
    padding: 0 16px;
    background: #16131b;
    color: #fdfaf4;
    font-size: 13.5px;
    font-weight: 500;
    transition: transform var(--dur-1) var(--ease-out);
  }
  @media (hover: hover) and (pointer: fine) {
    .first-go:hover {
      transform: translateY(-1px);
    }
  }
  .first-go:active {
    transform: translateY(1px) scale(0.985);
  }

  /* ---------- footer ---------- */
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 16px;
    padding-top: 10px;
    border-top: 1px solid var(--line-strong);
  }
  .refresh {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border: 1px solid var(--pill-line);
    font-size: 12.5px;
    font-weight: 500;
    color: var(--fg);
    transition: transform var(--dur-1) var(--ease-out);
  }
  .refresh:disabled {
    opacity: 0.6;
  }
  @media (hover: hover) and (pointer: fine) {
    .refresh:hover:not(:disabled) {
      transform: translateY(-1px);
    }
  }
  .refresh:active:not(:disabled) {
    transform: translateY(1px) scale(0.985);
  }
  .spin {
    display: grid;
  }
  .busy .spin {
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  :global([data-motion='reduced']) .busy .spin {
    animation: none;
  }
</style>
