<script lang="ts">
  /**
   * A song on a feed shelf: square sleeve, title, artist. The card is one button that plays the
   * song (or pauses it when it is the current one); like, queue and the full row menu (play
   * next, add to playlist) sit over the sleeve's corner, shown on hover and focus.
   */
  import type { Track } from '../../lib/ipc';
  import { player } from '../../lib/stores/player.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import LikeButton from '../library/LikeButton.svelte';
  import RowMenu from './RowMenu.svelte';
  import { displayTitle, playTrack, playTrackNext, queueTrack } from './track-actions';

  let { track, sub, eager = false }: { track: Track; sub?: string; eager?: boolean } = $props();

  const title = $derived(displayTitle(track));
  const current = $derived(player.track?.id === track.id);
  const live = $derived(current && player.status === 'playing');
  const subtitle = $derived(sub ?? (track.artists || 'Unknown artist'));
</script>

<div class="card" class:current>
  <button
    class="hit"
    onclick={() => playTrack(track)}
    aria-label="{live ? 'Pause' : 'Play'} {title}{track.artists ? ` by ${track.artists}` : ''}"
    title="{live ? 'Pause' : 'Play'}: {title}"
  >
    <span class="art">
      <Cover url={track.cover_url} cssPx={184} {eager}>
        <span class="fb"><Icon name="note" size={28} /></span>
      </Cover>
      <span class="badge" aria-hidden="true">
        {#if live}
          <span class="eq"><i></i><i></i><i></i></span>
        {:else}
          <Icon name="play" size={18} />
        {/if}
      </span>
    </span>
    <span class="name">{title}</span>
    <span class="sub">{subtitle}</span>
  </button>
  <div class="acts">
    <span class="chip"><LikeButton {track} size={15} /></span>
    <span class="chip">
      <button class="act" aria-label="Add {title} to the queue" title="Add to queue" onclick={() => queueTrack(track)}>
        <Icon name="queue" size={16} />
      </button>
    </span>
    <span class="chip">
      <RowMenu
        {track}
        display={title}
        onPlayNow={() => playTrack(track)}
        onPlayNext={() => playTrackNext(track)}
        onAddToQueue={() => queueTrack(track)}
      />
    </span>
  </div>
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
    background: color-mix(in oklab, var(--art-accent) 22%, var(--art-paper));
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
  /* The play mark: a small ink square in the lower-left corner, the poster's corner block. */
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
  .current .badge,
  .card:hover .badge,
  .hit:focus-visible .badge {
    opacity: 1;
    transform: none;
  }
  .current .badge {
    background: var(--art-accent);
    color: #fff;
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
  .current .name {
    color: var(--art-accent);
  }
  :global([data-theme='dark']) .current .name {
    color: color-mix(in oklab, var(--art-accent) 50%, var(--fg));
  }
  .sub {
    font-size: 12.5px;
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .acts {
    position: absolute;
    top: 8px;
    right: 8px;
    display: flex;
    gap: 4px;
    opacity: 0;
    transition: opacity var(--dur-2) var(--ease-out);
  }
  .card:hover .acts,
  .card:focus-within .acts,
  .acts:has(:global([aria-expanded='true'])) {
    opacity: 1;
  }
  @media (hover: none) {
    .acts {
      opacity: 1;
    }
    .acts .chip:not(:last-child) {
      display: none;
    }
  }
  .chip {
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: color-mix(in oklab, var(--art-paper) 88%, transparent);
    color: var(--fg);
    box-shadow: 0 2px 10px -4px rgba(0, 0, 0, 0.4);
  }
  .chip :global(.more) {
    opacity: 1;
  }
  .act {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    color: var(--fg);
    transition: transform var(--dur-1) var(--ease-out);
  }
  .act:focus-visible {
    border-radius: 50%;
  }
  .act:active {
    transform: scale(0.92);
  }
  @media (hover: hover) and (pointer: fine) {
    .card:hover {
      transform: translateY(-2px);
    }
    .card:hover .art :global(img) {
      transform: scale(1.03);
    }
    .act:hover {
      transform: scale(1.08);
    }
  }
  .eq {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 14px;
  }
  .eq i {
    width: 3px;
    height: 100%;
    background: currentColor;
    transform-origin: 50% 100%;
    animation: eq 0.9s ease-in-out infinite;
  }
  .eq i:nth-child(2) {
    animation-delay: -0.3s;
  }
  .eq i:nth-child(3) {
    animation-delay: -0.6s;
  }
  @keyframes eq {
    0%,
    100% {
      transform: scaleY(0.3);
    }
    50% {
      transform: scaleY(1);
    }
  }
  :global([data-motion='reduced']) .card,
  :global([data-motion='reduced']) .card:hover {
    transform: none;
  }
  :global([data-motion='reduced']) .eq i {
    animation: none;
  }
</style>
