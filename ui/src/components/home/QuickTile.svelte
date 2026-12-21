<script lang="ts">
  /**
   * A quick-access tile (Liked songs, a recent playlist, a recently played song): a compact
   * horizontal button with its art on the left. Click plays it; Liked and playlists also get
   * an "open in Library" button.
   */
  import type { QuickItem } from '../../lib/feed-build';
  import { player } from '../../lib/stores/player.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import PlaylistCover from '../library/PlaylistCover.svelte';
  import { displayTitle, openInLibrary, playList, playTrack } from './track-actions';

  let { item }: { item: QuickItem } = $props();

  const name = $derived(
    item.kind === 'liked' ? 'Liked songs' : item.kind === 'playlist' ? item.playlist.name : displayTitle(item.track),
  );
  const sub = $derived(
    item.kind === 'liked'
      ? `${item.count} ${item.count === 1 ? 'song' : 'songs'}`
      : item.kind === 'playlist'
        ? `Playlist · ${item.playlist.tracks.length}`
        : item.track.artists || 'Last played',
  );
  const live = $derived(item.kind === 'track' && player.track?.id === item.track.id && player.status === 'playing');

  function play() {
    if (item.kind === 'liked') playList(item.tracks, 'Liked songs');
    else if (item.kind === 'playlist') playList(item.playlist.tracks, item.playlist.name);
    else playTrack(item.track);
  }
</script>

<div class="tile" class:liked={item.kind === 'liked'}>
  <button class="hit" onclick={play} aria-label="{live ? 'Pause' : 'Play'} {name}, {sub}" title="{live ? 'Pause' : 'Play'}: {name}">
    <span class="art" aria-hidden="true">
      {#if item.kind === 'liked'}
        <span class="heart"><Icon name="heartFilled" size={22} /></span>
      {:else if item.kind === 'playlist'}
        <PlaylistCover tracks={item.playlist.tracks} cssPx={56} queue={item.playlist.kind === 'queue'} />
      {:else}
        <Cover url={item.track.cover_url} cssPx={56}><span class="fb"><Icon name="note" size={18} /></span></Cover>
      {/if}
    </span>
    <span class="text">
      <span class="name">{name}</span>
      <span class="sub">{sub}</span>
    </span>
    <span class="go" aria-hidden="true"><Icon name={live ? 'pause' : 'play'} size={14} /></span>
  </button>
  {#if item.kind !== 'track'}
    <button
      class="open"
      aria-label="Open {name} in the Library"
      title="Open in Library"
      onclick={() => openInLibrary(item.kind === 'playlist' ? item.playlist.id : null)}
    >
      <Icon name="arrowUpRight" size={15} />
    </button>
  {/if}
</div>

<style>
  .tile {
    position: relative;
    min-width: 0;
  }
  .hit {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 56px;
    padding: 0 10px 0 0;
    overflow: hidden;
    text-align: left;
    color: var(--fg);
    background: color-mix(in oklab, var(--fg) 6%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--fg) 10%, transparent);
    transition:
      background-color var(--dur-2) var(--ease-out),
      transform var(--dur-1) var(--ease-out);
  }
  .art {
    flex: none;
    width: 56px;
    height: 56px;
    overflow: hidden;
    background: var(--surface-hover);
  }
  .art :global(img) {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .heart {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    background: var(--art-accent);
    color: #fff;
  }
  .fb {
    color: var(--fg-muted);
  }
  .text {
    flex: 1;
    display: grid;
    min-width: 0;
  }
  .name {
    font-size: 13.5px;
    font-weight: 600;
    letter-spacing: -0.01em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    font-size: 11.5px;
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .go {
    flex: none;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--fg);
    color: var(--bg);
    opacity: 0;
    transform: scale(0.8);
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-2) var(--ease-out);
  }
  .tile:has(.open) .hit {
    padding-right: 38px;
  }
  .hit:hover .go,
  .hit:focus-visible .go {
    opacity: 1;
    transform: none;
  }
  .open {
    position: absolute;
    top: 50%;
    right: 6px;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    margin-top: -14px;
    border-radius: 50%;
    color: var(--fg-muted);
    opacity: 0;
    transition:
      opacity var(--dur-2) var(--ease-out),
      color var(--dur-2);
  }
  .open:focus-visible {
    border-radius: 50%;
  }
  .tile:hover .open,
  .tile:focus-within .open {
    opacity: 1;
  }
  .open:hover {
    color: var(--fg);
  }
  @media (hover: none) {
    .open {
      opacity: 1;
    }
    .go {
      display: none;
    }
  }
  @media (hover: hover) and (pointer: fine) {
    .hit:hover {
      background: color-mix(in oklab, var(--fg) 11%, transparent);
    }
  }
  .hit:active {
    transform: scale(0.985);
  }
  @media (max-width: 560px) {
    .hit {
      height: 48px;
      gap: 8px;
    }
    .art {
      width: 48px;
      height: 48px;
    }
    .go {
      display: none;
    }
  }
</style>
