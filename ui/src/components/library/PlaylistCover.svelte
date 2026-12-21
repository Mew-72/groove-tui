<script lang="ts">
  /**
   * A playlist's cover: a 2x2 mosaic of four distinct album arts, a single cover when there are
   * fewer, or a placeholder note when there are none (see `mosaicCovers`).
   */
  import type { Track } from '../../lib/ipc';
  import { mosaicCovers } from '../../lib/library-view';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';

  let { tracks, cssPx = 96, queue = false }: { tracks: Track[]; cssPx?: number; queue?: boolean } = $props();

  const covers = $derived(mosaicCovers(tracks));
  const tilePx = $derived(covers.length === 4 ? Math.ceil(cssPx / 2) : cssPx);
</script>

<span class="pc" class:mosaic={covers.length === 4} class:queue aria-hidden="true">
  {#if covers.length === 0}
    <span class="ph"><Icon name={queue ? 'queue' : 'note'} size={Math.round(cssPx / 4)} /></span>
  {:else}
    {#each covers as url (url)}
      <span class="cell">
        <Cover {url} cssPx={tilePx} eager>
          <span class="ph"><Icon name="note" size={14} /></span>
        </Cover>
      </span>
    {/each}
  {/if}
</span>

<style>
  .pc {
    display: grid;
    width: 100%;
    height: 100%;
    overflow: hidden;
    /* The Library sets --pc-bg to the poster accent; elsewhere the house teal. */
    background: var(--pc-bg, var(--lib-teal-2));
    color: #eafcff;
    transition: background-color var(--poster-fade, 0.6s ease);
  }
  .pc.queue {
    background: var(--lib-queue, #9a6b1f);
  }
  .pc.mosaic {
    grid-template-columns: 1fr 1fr;
    grid-template-rows: 1fr 1fr;
  }
  .cell {
    display: block;
    min-width: 0;
    min-height: 0;
  }
  .cell :global(img) {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .ph {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
  }
</style>
