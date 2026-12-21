<script module lang="ts">
  export type Jump = 'mixes' | 'recent' | 'charts';
</script>

<script lang="ts">
  /**
   * The chip row under the search field. All / Songs / Videos set the search result filter
   * (one choice, like a radio group). Mixes / Recent / Charts jump to their shelf; they show only
   * on the feed, and only when that shelf has something on it.
   */
  import { search } from '../../lib/stores/search.svelte';

  let {
    jumps = [],
    onfilter,
    onjump,
  }: {
    /** Shelves that exist right now (hidden while searching). */
    jumps?: Jump[];
    onfilter?: () => void;
    onjump?: (to: Jump) => void;
  } = $props();

  type Filter = 'all' | 'songs' | 'videos';
  const active = $derived<Filter | null>(
    search.showSongs && search.showVideos ? 'all' : search.showSongs ? 'songs' : search.showVideos ? 'videos' : null,
  );
  const FILTERS: { id: Filter; label: string; hint: string }[] = [
    { id: 'all', label: 'All', hint: 'Show songs and videos' },
    { id: 'songs', label: 'Songs', hint: 'Show only songs from YouTube Music' },
    { id: 'videos', label: 'Videos', hint: 'Show only videos from YouTube' },
  ];
  const JUMP_LABELS: Record<Jump, string> = { mixes: 'Mixes', recent: 'Recent', charts: 'Charts' };

  function pick(f: Filter) {
    search.showSongs = f !== 'videos';
    search.showVideos = f !== 'songs';
    onfilter?.();
  }
</script>

<div class="chips">
  <div class="group" role="group" aria-label="Show results from">
    {#each FILTERS as f (f.id)}
      <button class="chip" class:on={active === f.id} aria-pressed={active === f.id} title={f.hint} onclick={() => pick(f.id)}>
        {f.label}
      </button>
    {/each}
  </div>
  {#if jumps.length > 0}
    <span class="sep" aria-hidden="true"></span>
    <div class="group" role="group" aria-label="Jump to a shelf">
      {#each jumps as j (j)}
        <button class="chip jump" title="Jump to {JUMP_LABELS[j]}" onclick={() => onjump?.(j)}>{JUMP_LABELS[j]}</button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .chips {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
    /* Room for focus rings. */
    padding: 3px;
    margin: -3px;
  }
  .chips::-webkit-scrollbar {
    display: none;
  }
  .group {
    display: flex;
    gap: 6px;
    flex: none;
  }
  .chip {
    flex: none;
    height: 34px;
    padding: 0 14px;
    border: 1px solid var(--pill-line);
    font-size: 13px;
    font-weight: 500;
    color: var(--fg);
    white-space: nowrap;
    transition:
      transform var(--dur-1) var(--ease-out),
      background-color var(--dur-2),
      color var(--dur-2),
      border-color var(--dur-2);
  }
  .chip.on {
    background: var(--fg);
    border-color: var(--fg);
    color: var(--bg);
  }
  .chip.jump {
    border-style: dashed;
    color: var(--fg-muted);
  }
  @media (hover: hover) and (pointer: fine) {
    .chip:hover {
      transform: translateY(-1px);
    }
    .chip:not(.on):hover {
      background: var(--surface-hover);
      color: var(--fg);
    }
  }
  .chip:active {
    transform: translateY(1px) scale(0.985);
  }
  .sep {
    flex: none;
    width: 1px;
    height: 20px;
    background: var(--line-strong);
  }
</style>
