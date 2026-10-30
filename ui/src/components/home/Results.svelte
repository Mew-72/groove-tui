<script lang="ts">
  import { COLLAPSED_ROWS, search } from '../../lib/stores/search.svelte';
  import ErrorNotice from '../ErrorNotice.svelte';
  import ResultRow from './ResultRow.svelte';

  import { player } from '../../lib/stores/player.svelte';

  const SUGGESTIONS = ['low orbit', 'midnight ferry', 'velvet static'];
  /** Magic queries understood by the mock backend (see ipc.mock.ts). */
  const TEST_QUERIES = ['!bot', '!botplay', '!offline', '!empty', '!slow'];

  const songs = $derived(search.showSongs ? (search.expanded ? search.songs : search.songs.slice(0, COLLAPSED_ROWS)) : []);
  const videos = $derived(search.showVideos ? (search.expanded ? search.videos : search.videos.slice(0, COLLAPSED_ROWS)) : []);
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
      <section aria-labelledby="sec-songs">
        <h2 class="section pixel" id="sec-songs">Songs · YouTube Music</h2>
        <ul class="list">
          {#each songs as track, i (track.id)}
            <ResultRow {track} index={i} />
          {/each}
        </ul>
      </section>
    {/if}
    {#if videos.length > 0}
      <section aria-labelledby="sec-videos">
        <h2 class="section pixel" id="sec-videos">More from YouTube</h2>
        <ul class="list">
          {#each videos as track, i (track.id)}
            <ResultRow {track} index={i + songs.length} />
          {/each}
        </ul>
      </section>
    {/if}
  {:else}
    <div class="idle">
      <p class="hint">Start playing your song.</p>
      {#if player.backendKind === 'mock'}
      <p class="mock-note">Mock backend. Try a suggestion, or a test query.</p>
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
    display: grid;
    gap: var(--space-4);
    align-content: start;
  }
  .section {
    margin: 4px 8px 6px;
    font-size: 11px;
    color: var(--fg-muted);
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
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
