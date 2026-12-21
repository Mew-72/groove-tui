<script lang="ts">
  /** The keyboard shortcuts, inline (same list as the ? dialog, from lib/shortcut-list). */
  import { groupShortcuts } from '../../lib/shortcut-list';
  import { shortcutsHelp } from '../../lib/stores/shortcuts-help.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import type { SettingsSectionInfo } from './sections';

  let { info }: { info: SettingsSectionInfo } = $props();
  const groups = groupShortcuts();
  const id = $props.id();
</script>

<SettingsSection {info}>
  <div class="groups">
    {#each groups as g (g.group)}
      <div class="group" role="group" aria-labelledby="{id}-{g.group}">
        <h3 class="poster-label group-title" id="{id}-{g.group}">{g.group}</h3>
        <dl>
          {#each g.items as s (s.action)}
            <div class="item">
              <dt>
                {#each s.keys as k, i (i)}
                  {#if i > 0}<span class="sep" aria-hidden="true">{s.keys[0] === 'Shift' && i === 1 ? '+' : '/'}</span>{/if}
                  <kbd>{k}</kbd>
                {/each}
              </dt>
              <dd>{s.action}</dd>
            </div>
          {/each}
        </dl>
      </div>
    {/each}
  </div>
  <p class="foot">
    Shortcuts pause while you type in a field.
    <button type="button" class="link" onclick={() => shortcutsHelp.show()}>Press <kbd>?</kbd> anywhere</button> for this list.
  </p>
</SettingsSection>

<style>
  .groups {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--space-5) var(--space-6);
    padding: var(--space-4) 0;
    border-top: 1px solid var(--s-line);
  }
  .group-title {
    margin: 0 0 var(--space-2);
  }
  dl {
    display: grid;
    margin: 0;
  }
  .item {
    display: grid;
    grid-template-columns: 116px minmax(0, 1fr);
    align-items: baseline;
    gap: var(--space-3);
    padding: 7px 0;
    border-top: 1px solid var(--s-line);
    font-size: var(--text-sm);
  }
  dt,
  dd {
    margin: 0;
  }
  dt {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }
  .sep {
    color: var(--s-muted);
    font-size: var(--text-2xs);
  }
  kbd {
    display: inline-block;
    min-width: 22px;
    padding: 1px 6px;
    border: 1px solid var(--s-line-strong);
    border-radius: 4px;
    font-family: inherit;
    font-size: var(--text-xs);
    text-align: center;
    white-space: nowrap;
  }
  .foot {
    margin: 0;
    padding: var(--space-4) 0;
    border-top: 1px solid var(--s-line);
    font-size: var(--text-sm);
    color: var(--s-muted);
  }
  .link {
    color: var(--s-ink);
    text-decoration: underline;
    text-underline-offset: 3px;
    text-decoration-thickness: 1px;
  }
</style>
