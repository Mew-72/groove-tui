<script lang="ts">
  /**
   * The one gear button a page header carries: opens the Settings page (`ui.openSettings()`).
   * Same 36px round icon button as the other header tools.
   */
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';

  let { size = 19 }: { size?: number } = $props();
</script>

<button
  type="button"
  class="gear"
  aria-label="Settings"
  title="Settings"
  aria-current={ui.page === 'settings' ? 'page' : undefined}
  onclick={() => ui.openSettings()}
>
  <Icon name="settings" {size} />
</button>

<style>
  .gear {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    flex: none;
    border-radius: 50%;
    color: inherit;
    transition: transform var(--dur-3) var(--ease-out);
  }
  @media (hover: hover) and (pointer: fine) {
    .gear:hover {
      transform: rotate(45deg);
    }
  }
  .gear:active {
    transform: scale(0.94);
  }
  .gear:focus-visible {
    border-radius: 50%;
  }
  :global([data-motion='reduced']) .gear {
    transition: none;
  }
  :global([data-motion='reduced']) .gear:hover {
    transform: none;
  }
</style>
