<script lang="ts">
  import { cleanTitle } from '../../lib/format';
  import { EMPTY_TITLE } from '../../lib/player-ui';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';
  import Marquee from '../Marquee.svelte';

  const text = $derived(
    player.track ? `${cleanTitle(player.track.title)} • ${player.track.artists || 'Unknown'}.` : `${EMPTY_TITLE}.`,
  );
  const progress = $derived(player.track ? player.progress() : 0);
</script>

<!-- An ink strip with hairline corner squares: the "now playing" line of the poster. -->
<button
  class="bar"
  class:live={player.status === 'playing'}
  onclick={() => ui.go('now')}
  aria-label={player.track ? `Open player: ${text}` : 'Open player'}
>
  <span class="ico"><Icon name="disc" size={17} /></span>
  <span class="tag" aria-hidden="true">{player.status === 'playing' ? 'On air' : player.track ? 'Paused' : 'Idle'}</span>
  <Marquee {text} class="bar-text" speed={30} />
  <span class="chev" aria-hidden="true"><Icon name="chevronUp" size={16} /></span>
  <span class="progress" style:transform="scaleX({progress})" aria-hidden="true"></span>
  <i class="c tl" aria-hidden="true"></i><i class="c br" aria-hidden="true"></i>
</button>

<style>
  .bar {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 48px;
    padding: 0 16px;
    background: var(--panel);
    color: var(--panel-fg);
    text-align: left;
    transition: transform var(--dur-2) var(--ease-out);
  }
  @media (hover: hover) and (pointer: fine) {
    .bar:hover {
      transform: translateY(-2px);
    }
  }
  .bar:active {
    transform: translateY(1px) scale(0.985);
  }
  .bar :global(.bar-text) {
    flex: 1;
    min-width: 0;
    font-size: 16px;
    font-weight: 500;
    letter-spacing: -0.02em;
  }
  .ico {
    flex: none;
    display: grid;
  }
  .live .ico {
    animation: spin 1.8s linear infinite;
  }
  .tag {
    flex: none;
    padding-right: 12px;
    border-right: 1px solid rgba(255, 255, 255, 0.22);
    font-size: 10px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--panel-muted);
  }
  .live .tag {
    color: var(--led);
  }
  /* Quiet hint that the bar opens a second page: a slow bob, lifted on hover. */
  .chev {
    flex: none;
    display: grid;
    place-items: center;
    opacity: 0.55;
    animation: nudge 2.6s var(--ease-in-out) infinite;
    transition: opacity var(--dur-2) var(--ease-out);
  }
  .bar:hover .chev {
    opacity: 1;
    animation: none;
  }
  .progress {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: color-mix(in oklab, var(--art-accent2, #fff) 60%, #fff);
    transform-origin: 0 50%;
  }
  .c {
    position: absolute;
    width: 5px;
    height: 5px;
    background: var(--fg);
  }
  .tl {
    left: -3px;
    top: -3px;
  }
  .br {
    right: -3px;
    bottom: -3px;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes nudge {
    0%,
    100% {
      transform: translateY(1px);
    }
    50% {
      transform: translateY(-2px);
    }
  }
  @media (max-height: 599.98px) {
    .bar {
      height: 42px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .chev {
      animation: none;
    }
  }
</style>
