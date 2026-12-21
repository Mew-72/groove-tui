<script lang="ts">
  import type { Track } from '../../lib/ipc';
  import { library } from '../../lib/stores/library.svelte';
  import Icon from '../Icon.svelte';

  let {
    track,
    size = 18,
    variant = 'bare',
  }: { track: Track; size?: number; variant?: 'bare' | 'ring' } = $props();

  const liked = $derived(library.isLiked(track.id));
  const label = $derived(liked ? 'Remove from Liked' : 'Add to Liked');
</script>

<button
  class="like {variant}"
  class:on={liked}
  aria-pressed={liked}
  aria-label={label}
  title={label}
  onclick={() => void library.toggleLike(track)}
>
  <Icon name={liked ? 'heartFilled' : 'heart'} {size} />
</button>

<style>
  .like {
    display: grid;
    place-items: center;
    color: var(--fg);
    transition:
      transform var(--dur-2) var(--ease-spring),
      color var(--dur-2),
      border-color var(--dur-2);
  }
  .like.bare {
    width: 32px;
    height: 32px;
    border-radius: 50%;
  }
  .like.ring {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
  }
  .like:hover {
    transform: scale(1.1);
  }
  .like.ring:hover:not(.on) {
    border-color: var(--fg);
  }
  .like:active {
    transform: scale(0.88);
  }
  .like.on {
    color: var(--led);
    border-color: color-mix(in srgb, var(--led) 60%, transparent);
  }
  .like.on :global(svg) {
    animation: pop var(--dur-3) var(--ease-spring);
  }
  .like:focus-visible {
    border-radius: 50%;
  }
  @keyframes pop {
    0% {
      transform: scale(0.6);
    }
    60% {
      transform: scale(1.18);
    }
  }
  :global([data-motion='reduced']) .like.on :global(svg) {
    animation: none;
  }
</style>
