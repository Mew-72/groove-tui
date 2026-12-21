<script lang="ts">
  /** Header button that opens the app-wide shortcuts dialog (see ShortcutsDialog / Overlays). */
  import { shortcutsHelp } from '../lib/stores/shortcuts-help.svelte';
  import Icon from './Icon.svelte';
</script>

<button
  class="btn"
  aria-label="Keyboard shortcuts"
  aria-haspopup="dialog"
  aria-expanded={shortcutsHelp.open}
  aria-keyshortcuts="Shift+Slash"
  title="Keyboard shortcuts (?)"
  onclick={() => shortcutsHelp.show()}
>
  <Icon name="keyboard" size={19} />
</button>

<style>
  .btn {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border: 1px solid color-mix(in oklab, var(--art-ink) 34%, transparent);
    border-radius: 0;
    color: var(--art-ink);
    transition:
      background-color var(--dur-1) var(--ease-out),
      border-color var(--dur-1) var(--ease-out);
  }
  .btn:hover,
  .btn[aria-expanded='true'] {
    border-color: var(--art-ink);
    background: color-mix(in oklab, var(--art-ink) 7%, transparent);
  }
</style>
