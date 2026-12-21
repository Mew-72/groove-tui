<script lang="ts">
  /** One of your playlists on the feed: mosaic cover, name, song count. Click plays it from the top. */
  import type { Playlist } from '../../lib/ipc';
  import PlaylistCover from '../library/PlaylistCover.svelte';
  import Icon from '../Icon.svelte';
  import { openInLibrary, playList } from './track-actions';

  let { playlist }: { playlist: Playlist } = $props();

  const count = $derived(playlist.tracks.length);
  const sub = $derived(`${count} ${count === 1 ? 'song' : 'songs'}${playlist.kind === 'queue' ? ' · saved queue' : ''}`);
</script>

<div class="card">
  <button class="hit" onclick={() => playList(playlist.tracks, playlist.name)} aria-label="Play the playlist {playlist.name}, {sub}" disabled={count === 0}>
    <span class="art">
      <PlaylistCover tracks={playlist.tracks} cssPx={184} queue={playlist.kind === 'queue'} />
      <span class="badge" aria-hidden="true"><Icon name="play" size={18} /></span>
    </span>
    <span class="name">{playlist.name}</span>
    <span class="sub">{sub}</span>
  </button>
  <button class="open" aria-label="Open {playlist.name} in the Library" title="Open in Library" onclick={() => openInLibrary(playlist.id)}>
    <Icon name="arrowUpRight" size={16} />
  </button>
</div>

<style>
  .card {
    position: relative;
    min-width: 0;
    transition: transform 180ms var(--ease-out);
  }
  .hit {
    display: grid;
    gap: 2px;
    width: 100%;
    padding: 0;
    text-align: left;
    color: var(--fg);
  }
  .hit:disabled {
    opacity: 0.6;
  }
  .hit:focus-visible {
    outline-offset: 3px;
  }
  .art {
    position: relative;
    display: block;
    aspect-ratio: 1;
    margin-bottom: 8px;
    overflow: hidden;
    box-shadow: 0 0 0 1px color-mix(in oklab, var(--fg) 12%, transparent);
  }
  .badge {
    position: absolute;
    left: 8px;
    bottom: 8px;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    background: var(--panel);
    color: var(--panel-fg);
    opacity: 0;
    transform: translateY(4px);
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-2) var(--ease-out);
  }
  .card:hover .badge,
  .hit:focus-visible .badge {
    opacity: 1;
    transform: none;
  }
  .name {
    font-size: 14.5px;
    font-weight: 550;
    letter-spacing: -0.015em;
    line-height: 1.25;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    font-size: 12.5px;
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .open {
    position: absolute;
    top: 8px;
    right: 8px;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: color-mix(in oklab, var(--art-paper) 88%, transparent);
    color: var(--fg);
    box-shadow: 0 2px 10px -4px rgba(0, 0, 0, 0.4);
    opacity: 0;
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-1) var(--ease-out);
  }
  .open:focus-visible {
    border-radius: 50%;
  }
  .card:hover .open,
  .card:focus-within .open {
    opacity: 1;
  }
  .open:active {
    transform: scale(0.92);
  }
  @media (hover: none) {
    .open {
      opacity: 1;
    }
  }
  @media (hover: hover) and (pointer: fine) {
    .card:hover {
      transform: translateY(-2px);
    }
  }
  :global([data-motion='reduced']) .card,
  :global([data-motion='reduced']) .card:hover {
    transform: none;
  }
</style>
