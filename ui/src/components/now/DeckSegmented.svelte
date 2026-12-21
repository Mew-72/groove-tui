<script lang="ts">
  /**
   * Two-option segmented control: "Up next" | "Lyrics", bound to lyricsStore.open.
   * role=tablist with roving focus and arrow-key selection. The L shortcut toggles the same
   * store, so this stays in sync automatically (lyricsStore.open is reactive state).
   */
  import { lyricsStore } from '../../lib/stores/lyrics.svelte';

  // index 0 = Up next (open=false), index 1 = Lyrics (open=true)
  const selected = $derived(lyricsStore.open ? 1 : 0);

  function select(index: number) {
    const open = index === 1;
    if (lyricsStore.open !== open) lyricsStore.toggle();
  }

  function onKey(e: KeyboardEvent) {
    let target: number | null = null;
    if (e.key === 'ArrowRight') target = 1;
    else if (e.key === 'ArrowLeft') target = 0;
    else if (e.key === 'Home') target = 0;
    else if (e.key === 'End') target = 1;
    if (target === null) return;
    e.preventDefault();
    select(target);
    const id = target === 1 ? 'seg-lyrics' : 'seg-upnext';
    queueMicrotask(() => document.getElementById(id)?.focus());
  }
</script>

<div class="seg" role="tablist" aria-label="Panel view">
  <span class="ind" style:transform="translateX({selected * 100}%)" aria-hidden="true"></span>
  <button
    class="opt"
    role="tab"
    id="seg-upnext"
    aria-selected={selected === 0}
    aria-controls="deck-region"
    tabindex={selected === 0 ? 0 : -1}
    onclick={() => select(0)}
    onkeydown={onKey}
  >
    Up next
  </button>
  <button
    class="opt"
    role="tab"
    id="seg-lyrics"
    aria-selected={selected === 1}
    aria-controls="deck-region"
    tabindex={selected === 1 ? 0 : -1}
    onclick={() => select(1)}
    onkeydown={onKey}
  >
    Lyrics
  </button>
</div>

<style>
  .seg {
    position: relative;
    display: grid;
    grid-template-columns: 1fr 1fr;
    height: 34px;
    /* Poster tabs: a hairline frame, the selected half filled with ink. */
    border: 1px solid var(--np-line-strong);
  }
  /* The moving block sits under the labels; square corners like the poster's boxes. */
  .ind {
    position: absolute;
    top: 0;
    left: 0;
    width: 50%;
    height: 100%;
    background: var(--fg);
    transition: transform var(--dur-3) var(--ease-out);
  }
  :global([data-motion='reduced']) .ind {
    transition: none;
  }
  .opt {
    position: relative;
    z-index: 1;
    display: grid;
    place-items: center;
    height: 100%;
    padding: 0 12px;
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: var(--np-fg-muted);
    transition: color var(--dur-2) var(--ease-out);
  }
  .opt[aria-selected='true'] {
    color: var(--bg);
  }
  .opt:not([aria-selected='true']):hover {
    color: var(--fg);
  }
  .opt:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: 2px;
  }
</style>
