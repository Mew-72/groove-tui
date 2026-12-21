<script lang="ts">
  import { ui } from '../lib/stores/ui.svelte';
  import Icon from './Icon.svelte';

  const dark = $derived(ui.theme === 'dark');
</script>

<button
  class="theme"
  class:dark
  aria-label="Dark theme"
  aria-pressed={dark}
  aria-keyshortcuts="T"
  title={dark ? 'Switch to light theme (T)' : 'Switch to dark theme (T)'}
  onclick={() => ui.toggleTheme()}
>
  <span class="g sun"><Icon name="sun" size={19} /></span>
  <span class="g moon"><Icon name="moon" size={19} /></span>
</button>

<style>
  .theme {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    color: var(--fg);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .theme:hover {
    transform: scale(1.1);
  }
  .theme:focus-visible {
    border-radius: 50%;
  }
  .g {
    grid-area: 1 / 1;
    transition:
      transform var(--dur-4) var(--ease-spring),
      opacity var(--dur-2);
  }
  .moon {
    opacity: 0;
    transform: rotate(-120deg) scale(0.4);
  }
  .dark .sun {
    opacity: 0;
    transform: rotate(120deg) scale(0.4);
  }
  .dark .moon {
    opacity: 1;
    transform: none;
  }
</style>
