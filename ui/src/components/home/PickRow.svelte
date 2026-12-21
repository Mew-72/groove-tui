<script lang="ts">
  /**
   * A compact song row for the Quick picks and Top charts columns: optional chart number,
   * thumb, title and artist. The play button stretches over the row; like and the row menu
   * (play next, queue, add to playlist) sit above it on the right.
   */
  import type { Track } from '../../lib/ipc';
  import { player } from '../../lib/stores/player.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import LikeButton from '../library/LikeButton.svelte';
  import RowMenu from './RowMenu.svelte';
  import { displayTitle, playTrack, playTrackNext, queueTrack } from './track-actions';

  let { track, rank }: { track: Track; rank?: number } = $props();

  const title = $derived(displayTitle(track));
  const current = $derived(player.track?.id === track.id);
  const live = $derived(current && player.status === 'playing');
</script>

<div class="row" class:current class:ranked={rank !== undefined}>
  <button
    class="main"
    onclick={() => playTrack(track)}
    aria-label="{live ? 'Pause' : 'Play'} {title}{track.artists ? ` by ${track.artists}` : ''}{rank !== undefined ? `, number ${rank}` : ''}"
    title="{live ? 'Pause' : 'Play'}: {title}"
  >
    {#if rank !== undefined}<span class="rank" aria-hidden="true">{rank}</span>{/if}
    <span class="thumb">
      <Cover url={track.cover_url} cssPx={48}>
        <span class="fb"><Icon name="note" size={16} /></span>
      </Cover>
      <span class="over" aria-hidden="true">
        {#if live}<span class="eq"><i></i><i></i><i></i></span>{:else}<Icon name="play" size={16} />{/if}
      </span>
    </span>
    <span class="text">
      <span class="name">{title}</span>
      <span class="sub">{track.artists || 'Unknown artist'}</span>
    </span>
  </button>
  <div class="acts">
    <LikeButton {track} size={15} />
    <RowMenu
      {track}
      display={title}
      onPlayNow={() => playTrack(track)}
      onPlayNext={() => playTrackNext(track)}
      onAddToQueue={() => queueTrack(track)}
    />
  </div>
</div>

<style>
  .row {
    position: relative;
    display: flex;
    align-items: center;
    min-width: 0;
    height: 60px;
    border-bottom: 1px solid var(--line);
  }
  .row::before {
    content: '';
    position: absolute;
    inset: 0;
    background: var(--surface-hover);
    opacity: 0;
    transition: opacity var(--dur-2) var(--ease-out);
    pointer-events: none;
  }
  .row:hover::before,
  .row:focus-within::before,
  .row.current::before {
    opacity: 1;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 6px;
    text-align: left;
    color: var(--fg);
  }
  .main::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  .main:focus-visible {
    outline: none;
  }
  .main:focus-visible::after {
    outline: var(--focus-width, 2px) solid var(--focus, currentColor);
    outline-offset: -2px;
  }
  .rank {
    flex: none;
    width: 2.2ch;
    font-family: var(--font-serif);
    font-size: 24px;
    line-height: 1;
    text-align: right;
    font-variant-numeric: tabular-nums;
    color: var(--fg-muted);
  }
  .current .rank {
    color: var(--art-accent);
  }
  .thumb {
    position: relative;
    flex: none;
    width: 48px;
    height: 48px;
    overflow: hidden;
    background: var(--surface-hover);
  }
  .thumb :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .fb {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    color: var(--fg-muted);
  }
  .over {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.45);
    color: #fff;
    opacity: 0;
    transition: opacity var(--dur-2) var(--ease-out);
  }
  .row:hover .over,
  .main:focus-visible .over,
  .current .over {
    opacity: 1;
  }
  .text {
    display: grid;
    min-width: 0;
  }
  .name {
    font-size: 14.5px;
    font-weight: 550;
    letter-spacing: -0.015em;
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
  .acts {
    position: relative;
    z-index: 1;
    flex: none;
    display: flex;
    align-items: center;
    gap: 0;
    padding-right: 2px;
  }
  /* The heart shows on hover / focus, or when the song is liked. */
  .acts :global(.like) {
    opacity: 0;
    transition: opacity var(--dur-2) var(--ease-out);
  }
  .row:hover .acts :global(.like),
  .row:focus-within .acts :global(.like),
  .acts :global(.like.on) {
    opacity: 1;
  }
  @media (hover: none) {
    .acts :global(.like) {
      opacity: 1;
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
  :global([data-motion='reduced']) .eq i {
    animation: none;
  }
</style>
