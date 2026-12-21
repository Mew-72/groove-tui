<script lang="ts">
  /**
   * Title block, set like a poster masthead: a row of tiny tracked labels (play number,
   * "Vol. 01") with a small inset cover thumbnail, a hairline rule, then the readable title
   * in the serif display face, the artist, and a meta line with the source badge and length.
   * While a song is fetched the meta line says so. An empty deck gets the app's one empty
   * state (EMPTY_TITLE / EMPTY_HINT) and a Find a song button.
   */
  import { cleanTitle, formatTime } from '../../lib/format';
  import { EMPTY_HINT, EMPTY_TITLE, LOADING_NOTE, sourceLabel } from '../../lib/player-ui';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';

  import type { Snippet } from 'svelte';

  /** `actions`: buttons set at the end of the meta line (like, add to playlist). */
  let { showThumb = true, actions }: { showThumb?: boolean; actions?: Snippet } = $props();

  const track = $derived(player.track);
  const title = $derived(track ? cleanTitle(track.title) : EMPTY_TITLE);
  const source = $derived(track ? sourceLabel(track.from_youtube) : null);
  const dur = $derived(track?.duration_secs ? formatTime(track.duration_secs) : null);
  const loading = $derived(player.loading);
  /** Plays this session, this one included: the poster's catalogue number. */
  const no = $derived(String(player.history.length + (track ? 1 : 0)).padStart(2, '0'));
</script>

<div class="feature">
  <div class="head" aria-hidden="true">
    <span class="poster-label lab">No. {no} — {track ? 'Now playing' : 'Idle'}</span>
    <span class="poster-label lab vol">Vol. 01</span>
    {#if showThumb && track}
      <span class="thumb">
        <Cover url={track.cover_url} cssPx={40}><Icon name="note" size={16} /></Cover>
      </span>
    {/if}
  </div>
  <span class="rule" aria-hidden="true"></span>
  <div class="text">
    {#key track?.id ?? 'none'}
      <h2 class="title" title={track?.title}>{title}</h2>
      {#if track}
        <p class="artist">{track.artists || 'Unknown artist'}</p>
        <p class="meta">
          {#if source}
            <span class="source"><Icon name={track.from_youtube ? 'video' : 'note'} size={13} />{source}</span>
          {/if}
          {#if loading}
            <span class="loading" role="status"><span class="dots" aria-hidden="true"></span>{LOADING_NOTE}</span>
          {:else if dur}
            <span>{dur}</span>
          {/if}
          {#if actions}<span class="acts">{@render actions()}</span>{/if}
        </p>
      {:else}
        <p class="artist">{EMPTY_HINT}</p>
        <button class="find" onclick={() => ui.go('home')}><Icon name="search" size={15} /> Find a song</button>
      {/if}
    {/key}
  </div>
</div>

<style>
  /* The page compacts this block with custom properties (--tf-*): no masthead row, a one-line
     title, tighter gaps (short windows, lyrics views). */
  .feature {
    display: grid;
    gap: var(--tf-gap, var(--space-3));
    min-width: 0;
    /* A size container drives the title clamp off the block's own width. */
    container-type: inline-size;
  }
  .head {
    display: var(--tf-head, flex);
    align-items: center;
    gap: var(--space-3);
    min-height: 20px;
    min-width: 0;
    color: var(--fg);
  }
  .lab {
    font-size: 10.5px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--np-fg-muted);
    opacity: 1;
  }
  .vol {
    margin-left: auto;
    flex: none;
  }
  /* Small inset thumbnail (IRIS), framed by a hairline. */
  .thumb {
    flex: none;
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    margin: -10px 0;
    overflow: hidden;
    background: var(--np-surface-2);
    color: var(--np-fg-muted);
    outline: 1px solid var(--np-line-strong);
    outline-offset: 2px;
  }
  .rule {
    display: var(--tf-head, block);
    height: 1px;
    background: var(--np-line-strong);
  }
  .text {
    min-width: 0;
    animation: rise var(--dur-3) var(--ease-out) both;
  }
  :global([data-motion='reduced']) .text {
    animation: none;
  }
  /* The readable title: elegant serif (Gentle Breeze), two lines at most. */
  .title {
    margin: 0;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: var(--tf-title, clamp(30px, 8.2cqi, 56px));
    letter-spacing: -0.015em;
    line-height: 1;
    padding-bottom: 0.06em;
    display: -webkit-box;
    -webkit-line-clamp: var(--tf-lines, 2);
    line-clamp: var(--tf-lines, 2);
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .artist {
    margin: 6px 0 0;
    font-size: 16px;
    color: var(--np-fg-muted);
    letter-spacing: -0.01em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    min-height: 36px;
    margin: var(--tf-meta-gap, 10px) 0 0;
    font-size: 12.5px;
    color: var(--np-fg-muted);
    font-variant-numeric: tabular-nums;
  }
  /* Like / add to playlist: the meta line's right end. */
  .acts {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    margin-left: auto;
    color: var(--fg);
  }
  /* Source reads as a small square-cornered tag so it is noticed, without taking colour. */
  .source {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    padding: 0 8px;
    border: 1px solid var(--np-line-strong);
    color: var(--fg);
    font-weight: 550;
  }
  .loading {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .dots {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--led);
    animation: blink 0.9s ease-in-out infinite;
  }
  :global([data-motion='reduced']) .dots {
    animation: none;
  }
  .find {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin-top: var(--tf-meta-gap, 14px);
    height: 40px;
    padding: 0 18px;
    border-radius: var(--radius-s);
    background: var(--np-accent);
    color: var(--np-accent-fg);
    font-weight: 600;
    font-size: 14px;
    transition: transform var(--dur-2) var(--ease-out);
  }
  .find:hover {
    transform: translateY(-1px);
  }
  .find:active {
    transform: translateY(1px) scale(0.985);
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  @keyframes blink {
    50% {
      opacity: 0.25;
    }
  }
</style>
