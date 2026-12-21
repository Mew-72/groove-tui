<script lang="ts">
  /**
   * Home as a music feed in the Groove poster style. The page itself never scrolls: it is a
   * fixed-height grid beside SideNav (padding-left var(--rail-w), top offset var(--nav-top)).
   *  - Left column: the masthead (wordmark + greeting, the only moving part), the search sheet
   *    and chips (all fixed), then ONE scrolling pane: the search results as soon as there is a
   *    query, otherwise the feed shelves. The TrackBar sits pinned under it.
   *  - Right column (>= 1000px): NowPanel, the fixed "Now spinning / Up next" panel.
   * Below 1000px the panel hides, the shelves take the full width and the queue dropdown moves
   * next to the TrackBar.
   */
  import { untrack } from 'svelte';
  import { isFirstRun, mixSeeds, shelfId } from '../lib/feed-build';
  import { artPalette } from '../lib/stores/palette.svelte';
  import { feed } from '../lib/stores/feed.svelte';
  import { library } from '../lib/stores/library.svelte';
  import { search } from '../lib/stores/search.svelte';
  import { ui } from '../lib/stores/ui.svelte';
  import Icon from '../components/Icon.svelte';
  import QueueDropdown from '../components/QueueDropdown.svelte';
  import Feed from '../components/home/Feed.svelte';
  import FeedChips, { type Jump } from '../components/home/FeedChips.svelte';
  import Masthead from '../components/home/Masthead.svelte';
  import NowPanel from '../components/home/NowPanel.svelte';
  import Results from '../components/home/Results.svelte';
  import SearchField from '../components/home/SearchField.svelte';
  import TrackBar from '../components/home/TrackBar.svelte';

  let { searchInput = $bindable() }: { searchInput?: HTMLInputElement } = $props();

  let feedPane: HTMLDivElement | undefined = $state();

  /** Typing replaces the feed with results; clearing (X or Esc) brings the feed back. */
  const searching = $derived(search.query.trim().length > 0 || search.status !== 'idle');
  const canExpand = $derived(search.status === 'done' && (search.hasMore || search.expanded));

  const jumps = $derived.by<Jump[]>(() => {
    if (searching) return [];
    const out: Jump[] = [];
    if (mixSeeds(library.recent, library.liked, 1).length > 0) out.push('mixes');
    if (library.recent.length > 0) out.push('recent');
    if (feed.charts.data.length > 0 || feed.charts.status === 'error') out.push('charts');
    return out;
  });

  // Lazy feed: the first time Home shows with the library loaded (then cached for 30 min).
  $effect(() => {
    if (!library.ready) return;
    untrack(() => void feed.ensure());
  });

  function focusSearch() {
    searchInput?.focus({ preventScroll: true });
    searchInput?.select();
  }

  function onFilter() {
    // A filter with nothing typed yet: put the cursor in the field so the next keys search.
    if (!searching) focusSearch();
  }

  /** Scrolls only the feed pane (never the page) so the shelf's head lands at its top. */
  function jump(to: Jump) {
    const el = document.getElementById(shelfId(to));
    if (!el || !feedPane) return;
    const top = el.getBoundingClientRect().top - feedPane.getBoundingClientRect().top + feedPane.scrollTop - 12;
    feedPane.scrollTo({ top: Math.max(0, top), behavior: ui.reducedMotion ? 'auto' : 'smooth' });
    // Keyboard users land on the shelf's first item, not back at the chips.
    el.querySelector<HTMLElement>('.track button')?.focus({ preventScroll: true });
  }

  const firstRun = $derived(library.ready && isFirstRun(library.liked, library.playlists, library.recent));
</script>

<div class="home grain" style={artPalette.style}>
  <div class="main">
    <div class="head">
      <Masthead />

      <section class="search" aria-label="Search">
        <div class="sheet-wrap">
          <div class="sheet-block" aria-hidden="true"><span class="pixel">33</span></div>
          <div class="sheet">
            <div class="sheet-top">
              <span class="poster-label">Search · YouTube Music + YouTube</span>
              <span class="poster-label no">No. 33</span>
            </div>
            <SearchField bind:input={searchInput} help={false} placeholder="Search songs, artists, videos…" />
          </div>
        </div>
        <FeedChips {jumps} onfilter={onFilter} onjump={jump} />
      </section>
    </div>

    <div class="body">
      {#if searching}
        <div class="pane results-pane">
          <div class="results">
            <Results />
            {#if canExpand}
              <button class="expand" aria-expanded={search.expanded} onclick={() => (search.expanded = !search.expanded)}>
                <Icon name={search.expanded ? 'chevronUp' : 'chevronDown'} size={14} />
                {search.expandLabel}
              </button>
            {/if}
          </div>
        </div>
      {/if}
      <!-- Kept mounted (only hidden) while searching, so its scroll position and covers survive. -->
      <div class="pane feed-pane" class:off={searching} inert={searching} bind:this={feedPane}>
        <Feed onsearch={firstRun ? focusSearch : undefined} />
      </div>
    </div>

    <div class="bar-slot">
      <div class="bar-track"><TrackBar /></div>
      <div class="bar-queue"><QueueDropdown align="right" /></div>
    </div>
  </div>

  <div class="side">
    <NowPanel onsearch={focusSearch} />
  </div>
</div>

<style>
  /* ---------- the page: a fixed-height grid; nothing at this level scrolls ---------- */
  .home {
    --gut: clamp(16px, 2.6vw, 40px);
    --side: clamp(300px, 28vw, 440px);
    --sheet-bg: color-mix(in oklab, #fdfaf4 90%, var(--art-accent2));
    position: relative;
    box-sizing: border-box;
    height: 100%;
    height: 100dvh;
    padding-top: var(--nav-top, 0px);
    padding-left: var(--rail-w, 0px);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    overflow: hidden;
    overscroll-behavior: none;
    background-color: var(--art-paper);
    transition: background-color var(--poster-fade, 0.6s ease);
  }
  :global([data-theme='dark']) .home {
    --sheet-bg: color-mix(in oklab, #f1eadf 88%, var(--art-accent2));
  }
  .side {
    display: none;
    min-height: 0;
  }
  @media (min-width: 1000px) {
    .home {
      grid-template-columns: minmax(0, 1fr) var(--side);
    }
    .side {
      display: block;
      position: relative;
      z-index: 3;
    }
  }

  /* ---------- left column: fixed head, one scrolling pane, the TrackBar ---------- */
  .main {
    position: relative;
    z-index: 2;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  .head {
    position: relative;
    z-index: 3;
    display: grid;
    gap: clamp(10px, 2.4vh, 24px);
    min-width: 0;
    padding: clamp(10px, 2.4vh, 24px) var(--gut) clamp(10px, 1.8vh, 16px);
  }
  .body {
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    min-height: 0;
    border-top: 1px solid color-mix(in oklab, var(--fg) 10%, transparent);
  }
  .pane {
    grid-area: 1 / 1;
    min-width: 0;
    min-height: 0;
    overflow-x: hidden;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: clamp(12px, 2.4vh, 24px) var(--gut) clamp(20px, 4vh, 40px);
  }
  .feed-pane.off {
    visibility: hidden;
    pointer-events: none;
  }

  /* ---------- search sheet + chips ---------- */
  .search {
    display: grid;
    gap: 12px;
    min-width: 0;
    max-width: 760px;
  }
  .sheet-wrap {
    position: relative;
    padding: 0 10px 10px 0;
  }
  /* IRIS: the deep colour block the paper sheet overlaps. */
  .sheet-block {
    position: absolute;
    inset: 10px 0 0 10px;
    background: var(--art-accent);
    transition: background-color var(--poster-fade, 0.6s ease);
  }
  .sheet-block .pixel {
    position: absolute;
    right: 8px;
    bottom: -3px;
    font-size: 12px;
    color: color-mix(in oklab, var(--art-accent) 35%, #fff);
  }
  .sheet {
    position: relative;
    padding: 10px clamp(14px, 1.8vw, 22px) 12px;
    background: var(--sheet-bg);
    /* Ink on paper whatever the theme: the field reads these. */
    --fg: #16131b;
    --fg-muted: rgba(22, 19, 27, 0.72);
    --fg-faint: rgba(22, 19, 27, 0.6);
    --line: rgba(22, 19, 27, 0.12);
    --line-strong: rgba(22, 19, 27, 0.5);
    --bg: var(--sheet-bg);
    --focus: #1f5fd6;
    --field-h: 50px;
    --field-size: clamp(20px, 2vw, 28px);
    color: var(--fg);
  }
  .sheet-top {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding-bottom: 2px;
  }

  /* ---------- results ---------- */
  .results {
    display: grid;
    gap: 12px;
    justify-items: start;
    min-width: 0;
    max-width: 920px;
  }
  .results > :global(.results) {
    width: 100%;
  }
  .expand {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 36px;
    padding: 0 14px;
    background: var(--pill-solid-bg);
    color: var(--pill-solid-fg);
    font-size: 13px;
    font-weight: 500;
    transition: transform var(--dur-1) var(--ease-out);
  }
  @media (hover: hover) and (pointer: fine) {
    .expand:hover {
      transform: translateY(-1px);
    }
  }
  .expand:active {
    transform: translateY(1px) scale(0.985);
  }

  /* ---------- TrackBar (+ the queue when the right panel is hidden) ---------- */
  .bar-slot {
    position: relative;
    z-index: 4;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px var(--gut) 12px;
    border-top: 1px solid color-mix(in oklab, var(--fg) 10%, transparent);
  }
  .bar-track {
    flex: 1;
    min-width: 0;
  }
  .bar-queue {
    flex: none;
    color: var(--fg);
  }
  /* At the foot of the page the queue opens upwards. */
  .bar-queue :global(.panel) {
    top: auto;
    bottom: calc(100% + 8px);
    max-height: min(460px, calc(100dvh - var(--nav-top, 0px) - 96px));
    transform-origin: 100% 100%;
  }
  @media (min-width: 1000px) {
    .bar-queue {
      display: none;
    }
  }

  /* ---------- short windows: slim head so the pane keeps most of the height ---------- */
  @media (max-height: 599.98px) {
    .head {
      gap: 8px;
      padding-top: 8px;
      padding-bottom: 8px;
    }
    .sheet {
      padding-top: 4px;
      padding-bottom: 4px;
      --field-h: 40px;
      --field-size: 18px;
    }
    .sheet-top {
      display: none;
    }
    .sheet-wrap {
      padding: 0 7px 7px 0;
    }
    .sheet-block {
      inset: 7px 0 0 7px;
    }
    .search {
      gap: 8px;
    }
    .pane {
      padding-top: 10px;
    }
    .bar-slot {
      padding-top: 6px;
      padding-bottom: 8px;
    }
  }
  /* Wide and short: chips beside the search sheet instead of under it. */
  @media (min-width: 1000px) and (max-height: 599.98px) {
    .search {
      max-width: none;
      grid-template-columns: minmax(280px, 560px) minmax(0, 1fr);
      align-items: center;
      gap: 8px 20px;
    }
  }
  @media (max-width: 560px) {
    .sheet-top .no {
      display: none;
    }
  }
</style>
