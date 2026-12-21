<script lang="ts">
  /**
   * The curved band of song titles (Svelte Bits CurvedLoop), pinned above the Recent list.
   * It leads with the song playing now, then the latest plays, and is sized as a slim band so
   * the history list keeps the room.
   */
  import { cleanTitle } from '../../lib/format';
  import { loopText } from '../../lib/library-view';
  import { library } from '../../lib/stores/library.svelte';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import CurvedLoop from '../bits/CurvedLoop.svelte';

  const text = $derived(loopText(library.recent, player.track, cleanTitle, 4));
</script>

{#if text}
  <div class="loop">
    <CurvedLoop marqueeText={text} speed={ui.reducedMotion ? 0 : 0.9} curveAmount={70} fontSize={54} class="loop-text" />
  </div>
{/if}

<style>
  /* Bleeds to the page edges (the Library frame has no side padding), serif italic in ink. */
  .loop {
    --loop-fill: color-mix(in oklab, var(--art-ink) 88%, var(--art-accent));
    flex: none;
    margin: 0;
    /* The text sits above the path's start line, outside the SVG's box; keep it unclipped. */
    padding: clamp(14px, 3cqi, 40px) 0 clamp(4px, 1vw, 12px);
    max-height: 150px;
    overflow: hidden;
  }
  .loop :global(.loop-text) {
    font-family: var(--font-serif);
    font-style: italic;
    font-weight: 400;
    letter-spacing: -0.01em;
  }
  /* Short windows: the list needs the room more than the band. */
  @media (max-height: 640px) {
    .loop {
      display: none;
    }
  }
</style>
