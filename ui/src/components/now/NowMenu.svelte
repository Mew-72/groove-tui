<script lang="ts">
  /**
   * Fold content for the Now Playing top bar's NavMenu on narrow widths (< 900px container).
   * Rows: Mini player (same action as MiniPlayerButton -> miniHost.toggle), theme toggle, then
   * a "Keyboard shortcuts" label followed by the SHORTCUTS list as two-column rows.
   * Receives `close` from NavMenu so a row can dismiss the menu after acting.
   */
  import { miniHost } from '../../lib/mini/host.svelte';
  import { SHORTCUTS } from '../../lib/shortcuts';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';

  let { close }: { close: () => void } = $props();

  const miniLabel = $derived(miniHost.open ? 'Close mini player' : 'Mini player');
  const themeLabel = $derived(ui.theme === 'dark' ? 'Light theme' : 'Dark theme');
</script>

<button class="menu-row" aria-pressed={miniHost.open} onclick={() => { miniHost.toggle(); close(); }}>
  <Icon name="miniPlayer" size={18} />
  {miniLabel}
</button>

<button class="menu-row" onclick={() => { ui.toggleTheme(); close(); }}>
  <Icon name={ui.theme === 'dark' ? 'sun' : 'moon'} size={18} />
  {themeLabel}
</button>

<div class="menu-sep"></div>

<p class="menu-label">Keyboard shortcuts</p>
<dl class="keys">
  {#each SHORTCUTS as s (s.keys)}
    <dt><kbd>{s.keys}</kbd></dt>
    <dd>{s.action}</dd>
  {/each}
</dl>

<style>
  .keys {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 6px 14px;
    margin: 4px 12px 8px;
    font-size: 13px;
  }
  .keys dt,
  .keys dd {
    margin: 0;
    align-self: center;
  }
  .keys dd {
    color: var(--fg-muted);
  }
  kbd {
    font-family: inherit;
    font-size: 11.5px;
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid var(--line-strong);
    color: var(--fg-muted);
    white-space: nowrap;
  }
</style>
