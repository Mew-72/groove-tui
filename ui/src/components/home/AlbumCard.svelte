<script lang="ts">
  /**
   * A new release on the feed: sleeve, title, artist and year. Click: fetch the album's tracks
   * (cached) and play it from the top; the queue button appends the whole album.
   */
  import type { FeedAlbum } from '../../lib/ipc';
  import { toIpcError } from '../../lib/ipc';
  import { feed } from '../../lib/stores/feed.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import { playList, queueList } from './track-actions';

  let { album, eager = false }: { album: FeedAlbum; eager?: boolean } = $props();

  let busy = $state<'play' | 'queue' | null>(null);
  const sub = $derived([album.artist, album.year].filter(Boolean).join(' · '));

  async function run(kind: 'play' | 'queue') {
    if (busy) return;
    busy = kind;
    try {
      const tracks = await feed.album(album.id);
      if (tracks.length === 0) ui.flash('This album has no playable songs');
      else if (kind === 'play') playList(tracks, album.title);
      else await queueList(tracks, album.title);
    } catch (error) {
      ui.flash(toIpcError(error).message);
    } finally {
      busy = null;
    }
  }
</script>

<div class="card">
  <button class="hit" onclick={() => run('play')} aria-label="Play the album {album.title} by {album.artist}" aria-busy={busy === 'play'}>
    <span class="art">
      <Cover url={album.cover_url} cssPx={184} {eager}>
        <span class="fb"><Icon name="disc" size={28} /></span>
      </Cover>
      <span class="badge" class:busy={busy === 'play'} aria-hidden="true"><Icon name="play" size={18} /></span>
    </span>
    <span class="name">{album.title}</span>
    <span class="sub">{sub}</span>
  </button>
  <button
    class="queue"
    aria-label="Add the album {album.title} to the queue"
    title="Add album to queue"
    disabled={busy !== null}
    onclick={() => run('queue')}
  >
    <Icon name="queue" size={16} />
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
  .hit:focus-visible {
    outline-offset: 3px;
  }
  .art {
    position: relative;
    display: block;
    aspect-ratio: 1;
    margin-bottom: 8px;
    overflow: hidden;
    background: color-mix(in oklab, var(--art-accent2) 30%, var(--art-paper));
    box-shadow: 0 0 0 1px color-mix(in oklab, var(--fg) 12%, transparent);
  }
  .art :global(img) {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition:
      opacity var(--dur-3) var(--ease-out),
      transform 180ms var(--ease-out);
  }
  .fb {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    color: var(--fg-muted);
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
  .hit:focus-visible .badge,
  .badge.busy {
    opacity: 1;
    transform: none;
  }
  .badge.busy {
    animation: pulse 0.9s ease-in-out infinite;
  }
  .name {
    font-size: 14.5px;
    font-weight: 550;
    letter-spacing: -0.015em;
    line-height: 1.25;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .sub {
    font-size: 12.5px;
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .queue {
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
  .queue:focus-visible {
    border-radius: 50%;
  }
  .card:hover .queue,
  .card:focus-within .queue {
    opacity: 1;
  }
  .queue:disabled {
    opacity: 0.5;
  }
  .queue:active:not(:disabled) {
    transform: scale(0.92);
  }
  @media (hover: none) {
    .queue {
      opacity: 1;
    }
  }
  @media (hover: hover) and (pointer: fine) {
    .card:hover {
      transform: translateY(-2px);
    }
    .card:hover .art :global(img) {
      transform: scale(1.03);
    }
  }
  @keyframes pulse {
    50% {
      opacity: 0.5;
    }
  }
  :global([data-motion='reduced']) .card,
  :global([data-motion='reduced']) .card:hover {
    transform: none;
  }
  :global([data-motion='reduced']) .badge.busy {
    animation: none;
  }
</style>
