<script lang="ts">
  import { player } from '../../lib/stores/player.svelte';
  import Icon from '../Icon.svelte';

  let { size = 52, variant = 'plain' }: { size?: number; variant?: 'plain' | 'solid' } = $props();

  const showPause = $derived(player.status === 'playing' || player.status === 'loading');
  const label = $derived(
    player.status === 'loading'
      ? 'Loading'
      : player.status === 'playing'
        ? 'Pause'
        : player.status === 'error' && player.track
          ? 'Retry'
          : 'Play',
  );
  const disabled = $derived(!player.track && player.queue.length === 0);
</script>

<button
  class="pp {variant}"
  class:pause={showPause}
  class:loading={player.status === 'loading'}
  style:--size="{size}px"
  aria-label={label}
  title="{label} (Space)"
  {disabled}
  onclick={() => player.togglePlay()}
>
  <span class="glyph play"><Icon name="play" size={size * 0.56} /></span>
  <span class="glyph pausei"><Icon name="pause" size={size * 0.56} /></span>
  <span class="ring" aria-hidden="true"></span>
</button>

<style>
  .pp {
    position: relative;
    display: grid;
    place-items: center;
    width: var(--size);
    height: var(--size);
    border-radius: 50%;
    color: var(--fg);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .pp.solid {
    background: var(--fg);
    color: var(--bg);
  }
  .pp:hover:not(:disabled) {
    transform: scale(1.06);
  }
  .pp:active:not(:disabled) {
    transform: scale(0.92);
  }
  .pp:disabled {
    opacity: 0.4;
  }
  .pp:focus-visible {
    border-radius: 50%;
  }
  .glyph {
    grid-area: 1 / 1;
    transition:
      transform var(--dur-3) var(--ease-spring),
      opacity var(--dur-2) var(--ease-out);
  }
  /* Morph: the outgoing glyph rotates and shrinks away while the new one turns in. */
  .play {
    transform: translateX(6%);
  }
  .pausei {
    opacity: 0;
    transform: rotate(-90deg) scale(0.4);
  }
  .pause .play {
    opacity: 0;
    transform: rotate(90deg) scale(0.4);
  }
  .pause .pausei {
    opacity: 1;
    transform: none;
  }
  .loading .pausei {
    opacity: 0.35;
  }
  .ring {
    position: absolute;
    inset: 2px;
    border-radius: 50%;
    border: 2px solid transparent;
    border-top-color: currentColor;
    opacity: 0;
    transition: opacity var(--dur-2);
  }
  .loading .ring {
    opacity: 0.9;
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
