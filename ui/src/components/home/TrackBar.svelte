<script lang="ts">
  import { cleanTitle } from '../../lib/format';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';
  import Marquee from '../Marquee.svelte';

  const text = $derived(
    player.track ? `${cleanTitle(player.track.title)} • ${player.track.artists || 'Unknown'}.` : 'Nothing playing yet.',
  );
  const progress = $derived(player.track ? player.progress() : 0);
</script>

<button
  class="bar"
  class:live={player.status === 'playing'}
  onclick={() => ui.go('now')}
  aria-label={player.track ? `Open player: ${text}` : 'Open player'}
>
  <span class="ico"><Icon name="disc" size={18} /></span>
  <Marquee {text} class="bar-text" speed={30} />
  <span class="progress" style:transform="scaleX({progress})" aria-hidden="true"></span>
</button>

<style>
  .bar {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    max-width: 420px;
    height: 56px;
    padding: 0 22px;
    overflow: hidden;
    border-radius: var(--radius-xs);
    background: linear-gradient(90deg, var(--bar-from) 0%, var(--bar-from) 45%, var(--bar-to) 100%);
    color: var(--bar-fg);
    text-align: left;
    transition: transform var(--dur-3) var(--ease-out);
  }
  .bar:hover {
    transform: translateX(4px);
  }
  .bar:active {
    transform: scale(0.98);
  }
  .bar :global(.bar-text) {
    flex: 1;
    font-size: 21px;
    font-weight: 500;
    letter-spacing: -0.035em;
  }
  .ico {
    flex: none;
    transition: transform var(--dur-4) var(--ease-out);
  }
  .live .ico {
    animation: spin 1.8s linear infinite;
  }
  .progress {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--bar-fg);
    opacity: 0.6;
    transform-origin: 0 50%;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
