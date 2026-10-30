<script lang="ts">
  import { miniHost } from '../lib/mini/host.svelte';
  import Icon from './Icon.svelte';

  let { size = 19 }: { size?: number } = $props();
  const label = $derived(miniHost.open ? 'Close mini player' : 'Open mini player');
</script>

<button class="mini-btn" class:on={miniHost.open} aria-label={label} aria-pressed={miniHost.open} title={label} onclick={() => miniHost.toggle()}>
  <Icon name="miniPlayer" {size} />
</button>

<style>
  .mini-btn {
    position: relative;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    color: var(--fg);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .mini-btn::after {
    content: '';
    position: absolute;
    bottom: 3px;
    left: 50%;
    width: 4px;
    height: 4px;
    margin-left: -2px;
    border-radius: 50%;
    background: var(--led);
    opacity: 0;
    transform: scale(0);
    transition:
      opacity var(--dur-2),
      transform var(--dur-3) var(--ease-spring);
  }
  .mini-btn.on::after {
    opacity: 1;
    transform: none;
  }
  .mini-btn:hover {
    transform: scale(1.1);
  }
  .mini-btn:focus-visible {
    border-radius: 50%;
  }
</style>
