<script lang="ts">
  import { countLabel } from '../../lib/search-view';
  import { player } from '../../lib/stores/player.svelte';
  import { search } from '../../lib/stores/search.svelte';
  import ErrorNotice from '../ErrorNotice.svelte';
  import Icon from '../Icon.svelte';
  import ResultRow from './ResultRow.svelte';

  const SUGGESTIONS = ['low orbit', 'midnight ferry', 'velvet static'];
  /** Magic queries understood by the mock backend (see ipc.mock.ts). */
  const TEST_QUERIES = ['!bot', '!botplay', '!offline', '!empty', '!slow'];

  const songs = $derived(search.view.songs);
  const videos = $derived(search.view.videos);
  const hiddenByFilter = $derived(search.results.length > 0 && songs.length === 0 && videos.length === 0);
</script>

<div class="results" aria-busy={search.status === 'loading'}>
  {#if search.status === 'loading'}
    <p class="sr-only" role="status">Searching for {search.lastQuery}</p>
    <div class="skeleton" aria-hidden="true">
      <span class="heading-skel"></span>
      {#each [0, 1, 2, 3, 4] as i (i)}
        <div class="skel-row" style:--i={i}>
          <span class="skel-thumb"></span>
          <span class="skel-lines"><span></span><span></span></span>
        </div>
      {/each}
    </div>
  {:else if search.status === 'error' && search.error}
    <ErrorNotice error={search.error} context="Search" onretry={() => search.retry()} />
  {:else if search.status === 'done' && search.results.length === 0}
    <div class="empty" role="status">
      <p class="big">No results for “{search.lastQuery}”.</p>
      <p>Check the spelling, or try the artist name with the song title.</p>
    </div>
  {:else if search.status === 'done'}
    <p class="sr-only" role="status">{search.songs.length} songs and {search.videos.length} YouTube videos found</p>
    {#if hiddenByFilter}
      <div class="empty"><p>Both sections are switched off. Turn on Songs or Videos above.</p></div>
    {/if}
    {#if songs.length > 0}
      <section class="sec" aria-labelledby="sec-songs">
        <h2 class="section" id="sec-songs">
          <span class="sec-name pixel"><Icon name="note" size={13} stroke={2} />YouTube Music</span>
          <span class="sec-count">{countLabel(search.songs.length, 'song')}</span>
        </h2>
        <ul class="list">
          {#each songs as track, i (track.id)}
            <ResultRow {track} index={i} />
          {/each}
        </ul>
      </section>
    {/if}
    {#if videos.length > 0}
      <section class="sec" aria-labelledby="sec-videos">
        <h2 class="section" id="sec-videos">
          <span class="sec-name pixel"><Icon name="video" size={13} stroke={2} />YouTube</span>
          <span class="sec-count">{countLabel(search.videos.length, 'video')}</span>
        </h2>
        <ul class="list">
          {#each videos as track, i (track.id)}
            <ResultRow {track} index={i + songs.length} />
          {/each}
        </ul>
      </section>
    {/if}
  {:else}
    <div class="idle">
      <p class="hint">Search a song to line it up on the deck.</p>
      {#if player.backendKind === 'mock'}
      <p class="mock-note">Mock backend — try a suggestion, or a test query.</p>
      <div class="chips">
        {#each [...SUGGESTIONS, ...TEST_QUERIES] as s (s)}
          <button
            class="chip"
            onclick={() => {
              search.query = s;
              void search.run(s);
            }}>{s}</button
          >
        {/each}
      </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .results {
    container: results / inline-size;
    display: grid;
    gap: var(--space-5);
    align-content: start;
  }
  /* Each section opens with the same heading bar: source on the left, count on the right,
     a hairline under it. The gap above is the grid gap, so spacing stays even. */
  .section {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin: 0;
    padding: 8px;
    border-top: 1px solid var(--fg);
    border-bottom: 1px solid var(--line);
    font-size: 11px;
    font-weight: 400;
    color: var(--fg-muted);
  }
  .sec-name {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    color: var(--fg);
  }
  .sec-count {
    font-size: 10.5px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    font-variant-numeric: tabular-nums;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
  }
  .empty {
    padding: var(--space-4) 8px;
    color: var(--fg-muted);
    animation: fade-in var(--dur-3) var(--ease-out) both;
  }
  .empty p {
    margin: 0 0 4px;
  }
  .empty .big {
    color: var(--fg);
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .idle {
    padding: 4px 0;
  }
  .hint {
    margin: 0 0 12px;
    font-size: 14px;
  }
  .mock-note {
    margin: 0 0 8px;
    font-size: 12px;
    color: var(--fg-faint);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .chip {
    height: 30px;
    padding: 0 12px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--line-strong);
    font-size: 13px;
    color: var(--fg-muted);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .chip:hover {
    color: var(--fg);
    transform: translateY(-2px);
  }
  .skeleton {
    display: grid;
    gap: 10px;
    padding: 4px 8px;
  }
  .heading-skel {
    width: 160px;
    height: 10px;
    border-radius: 3px;
    background: var(--skeleton);
  }
  .skel-row {
    display: flex;
    gap: 12px;
    align-items: center;
    animation: pulse 1.3s ease-in-out infinite;
    animation-delay: calc(var(--i) * 90ms);
  }
  .skel-thumb {
    width: 42px;
    height: 42px;
    border-radius: var(--radius-s);
    background: var(--skeleton);
  }
  .skel-lines {
    display: grid;
    gap: 7px;
    flex: 1;
  }
  .skel-lines span {
    height: 11px;
    border-radius: 3px;
    background: var(--skeleton);
    width: 70%;
  }
  .skel-lines span + span {
    width: 40%;
    height: 9px;
  }
  @keyframes pulse {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.45;
    }
  }
  @keyframes fade-in {
    from {
      opacity: 0;
    }
  }
</style>
