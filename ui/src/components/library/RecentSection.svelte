<script lang="ts">
  import { cleanTitle } from '../../lib/format';
  import { groupByRecency, timeAgo } from '../../lib/library-format';
  import {
    HISTORY_RANGES,
    HISTORY_RANGE_LABELS,
    filterHistory,
    onRepeat,
    playsOf,
    type HistoryRange,
  } from '../../lib/library-view';
  import { library } from '../../lib/stores/library.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';
  import LabelChips from './LabelChips.svelte';
  import LibraryRow from './LibraryRow.svelte';

  // A reactive "now" refreshed each minute so the time-ago labels stay honest.
  let now = $state(Date.now());
  $effect(() => {
    const id = setInterval(() => (now = Date.now()), 60_000);
    return () => clearInterval(id);
  });

  let query = $state('');
  let range = $state<HistoryRange>('all');

  const entries = $derived(library.recent);
  const shown = $derived(filterHistory(entries, query, range, now));
  // Replay plays from the clicked song through the rest of the visible history.
  const tracks = $derived(shown.map((e) => e.track));
  const groups = $derived(groupByRecency(shown, (e) => e.played_at, now));
  const filtering = $derived(query.trim() !== '' || range !== 'all');
  const repeatPick = $derived(onRepeat(entries, now));

  function resetFilters() {
    query = '';
    range = 'all';
  }

  let confirmingClear = $state(false);

  function clear() {
    void library.clearRecent();
    ui.announce('Cleared recent plays');
    confirmingClear = false;
  }
</script>

<div class="recent">
  {#if entries.length > 0}
    <div class="list-head">
      <div class="head-text">
        <span class="poster-label">Played history</span>
        {#if repeatPick}
          <span class="repeat">
            Lately on repeat: <em>{cleanTitle(repeatPick.track.title)}</em>
            <span class="poster-label plays">{repeatPick.plays} plays</span>
          </span>
        {/if}
      </div>
      {#if confirmingClear}
        <span class="confirm" role="group" aria-label="Clear all history?">
          <span class="confirm-q">Clear all {entries.length} plays?</span>
          <button class="lbtn danger" onclick={clear}>Clear all</button>
          <button class="lbtn" onclick={() => (confirmingClear = false)}>Keep</button>
        </span>
      {:else}
        <button class="lbtn ghost-danger" onclick={() => (confirmingClear = true)}>
          <Icon name="trash" size={14} /> Clear
        </button>
      {/if}
    </div>

    <div class="filters">
      <label class="search">
        <Icon name="search" size={15} />
        <input
          type="search"
          bind:value={query}
          placeholder="Search history…"
          aria-label="Search played history"
          onkeydown={(e) => {
            if (e.key === 'Escape' && query) {
              query = '';
              e.stopPropagation();
            }
          }}
        />
      </label>
      <LabelChips label="When" options={HISTORY_RANGES} labels={HISTORY_RANGE_LABELS} value={range} onselect={(r) => (range = r)} />
    </div>

    {#each groups as g (g.group)}
      <section class="group">
        <div class="group-label poster-label"><span class="rule"></span>{g.label}<span class="group-count">{g.items.length}</span></div>
        <ul class="list">
          {#each g.items as e (e.track.id)}
            {@const plays = playsOf(e)}
            <LibraryRow
              track={e.track}
              index={tracks.findIndex((t) => t.id === e.track.id)}
              list={tracks}
              meta={plays > 1 ? `${plays}× · ${timeAgo(e.played_at, now)}` : timeAgo(e.played_at, now)}
              popoverAlign="right"
            />
          {/each}
        </ul>
      </section>
    {:else}
      <div class="no-match">
        <p>No plays match{query.trim() ? ` "${query.trim()}"` : ''}{range !== 'all' ? ` in ${HISTORY_RANGE_LABELS[range].toLowerCase()}` : ''}.</p>
        {#if filtering}<button class="lbtn" onclick={resetFilters}>Show all history</button>{/if}
      </div>
    {/each}
  {:else}
    <div class="empty">
      <span class="empty-disc" aria-hidden="true"><Icon name="sparkle" size={24} /></span>
      <span class="poster-label">Side B · Blank</span>
      <h3>Nothing played yet</h3>
      <p>Songs you play show up here, newest first.</p>
      <button class="lbtn solid" onclick={() => ui.go('home')}>
        <Icon name="search" size={14} /> Find something to play
      </button>
    </div>
  {/if}
</div>

<style>
  .recent {
    display: flex;
    flex-direction: column;
    gap: clamp(14px, 2.4vh, 24px);
  }
  .list-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 10px 16px;
  }
  .head-text {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .repeat {
    min-width: 0;
    font-size: 14px;
    color: var(--fg-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .repeat em {
    font-family: var(--font-serif);
    font-size: 22px;
    color: var(--fg);
  }
  .plays {
    margin-left: 6px;
  }
  .confirm {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .confirm-q {
    font-size: 13px;
    color: var(--fg-muted);
  }

  /* ---------- search + date chips ---------- */
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 24px;
    padding: 6px 0;
    border-top: 1px solid var(--line-strong);
    border-bottom: 1px solid var(--line);
  }
  .search {
    flex: 1 1 220px;
    max-width: 360px;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 38px;
    color: var(--fg-muted);
  }
  .search:focus-within {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: 2px;
  }
  .search input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    background: transparent;
    color: var(--fg);
    font-family: var(--font-serif);
    font-size: 20px;
    outline: none;
  }
  .search input::placeholder {
    color: var(--fg-muted);
    font-style: italic;
  }

  /* ---------- groups ---------- */
  .group {
    display: grid;
    gap: 6px;
  }
  .group-label {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 6px 0 0;
  }
  .rule {
    width: 22px;
    height: 1px;
    background: currentColor;
  }
  .group-count {
    margin-left: auto;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    border-top: 1px solid var(--line-strong);
  }
  .no-match {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding: 18px 0;
    font-size: 14px;
    color: var(--fg-muted);
  }
  .no-match p {
    margin: 0;
  }

  /* ---------- empty ---------- */
  .empty {
    display: grid;
    justify-items: start;
    gap: 10px;
    max-width: 460px;
    padding: clamp(10px, 4vh, 40px) 0;
    border-top: 1px solid var(--line-strong);
  }
  .empty-disc {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    margin-top: 16px;
    border-radius: 50%;
    background: var(--art-accent2);
    color: color-mix(in oklab, var(--art-accent2) 18%, #000);
  }
  .empty h3 {
    margin: 0;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: clamp(30px, 4cqi, 44px);
    line-height: 1;
  }
  .empty p {
    margin: 0 0 4px;
    font-size: 14px;
    color: var(--fg-muted);
  }
</style>
