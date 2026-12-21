<script lang="ts">
  /**
   * Library settings. "Clear play history" empties Recent (backend `recent_clear`) after a
   * confirm in a native modal <dialog>: focus is trapped, Esc cancels, focus returns to the button.
   */
  import { library } from '../../lib/stores/library.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import SettingRow from './SettingRow.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import type { SettingsSectionInfo } from './sections';

  let { info }: { info: SettingsSectionInfo } = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let busy = $state(false);
  const titleId = $props.id();

  const count = $derived(library.recent.length);
  const hint = $derived(
    count === 0
      ? 'Recent is empty. Liked songs and playlists are never touched.'
      : `${count} ${count === 1 ? 'song' : 'songs'} in Recent. Liked songs and playlists stay.`,
  );

  async function confirmClear() {
    busy = true;
    try {
      await library.clearRecent();
      ui.flash('History cleared');
      ui.announce('Play history cleared');
    } finally {
      busy = false;
      dialog?.close();
    }
  }

  // Backdrop click cancels (a listener, so the dialog element stays non-interactive for a11y).
  $effect(() => {
    const el = dialog;
    if (!el) return;
    const onClick = (e: MouseEvent) => {
      if (e.target === el && !busy) el.close();
    };
    el.addEventListener('click', onClick);
    return () => el.removeEventListener('click', onClick);
  });
</script>

<SettingsSection {info}>
  <SettingRow label="Clear play history" {hint}>
    {#snippet control({ labelId, hintId })}
      <button
        type="button"
        class="btn"
        aria-labelledby={labelId}
        aria-describedby={hintId}
        aria-haspopup="dialog"
        disabled={count === 0 || !library.ready}
        onclick={() => dialog?.showModal()}
      >
        Clear history
      </button>
    {/snippet}
  </SettingRow>
</SettingsSection>

<dialog class="confirm" bind:this={dialog} aria-labelledby={titleId}>
  <p class="poster-label">Library · Recent</p>
  <h2 class="title" id={titleId}>Clear play history?</h2>
  <p class="body">
    This removes all {count} {count === 1 ? 'song' : 'songs'} from Recent. Liked songs and playlists stay. It can’t be undone.
  </p>
  <div class="actions">
    <button type="button" class="btn ghost" onclick={() => dialog?.close()} disabled={busy}>Cancel</button>
    <button type="button" class="btn danger" onclick={confirmClear} disabled={busy}>
      {busy ? 'Clearing…' : 'Clear history'}
    </button>
  </div>
</dialog>

<style>
  .btn {
    min-height: 36px;
    padding: 0 16px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--s-line-strong);
    font-size: var(--text-sm);
    font-weight: 550;
    color: inherit;
    transition:
      background-color var(--dur-2) var(--ease-out),
      color var(--dur-2) var(--ease-out);
  }
  .btn:hover:not(:disabled) {
    background: var(--s-hover);
  }
  .btn:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .confirm {
    width: min(420px, calc(100vw - 32px));
    padding: 22px 24px 20px;
    border: 0;
    border-radius: var(--radius-dialog);
    background: var(--panel);
    color: var(--panel-fg);
    box-shadow: 0 32px 64px -20px rgba(0, 0, 0, 0.6);
  }
  .confirm::backdrop {
    background: rgba(0, 0, 0, 0.5);
  }
  .confirm .poster-label {
    margin: 0 0 6px;
    color: var(--panel-muted);
  }
  .title {
    margin: 0;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: 32px;
    line-height: 1;
  }
  .body {
    margin: 12px 0 20px;
    font-size: var(--text-sm);
    line-height: 1.5;
    color: var(--panel-muted);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
  }
  .confirm .btn {
    border-color: rgba(255, 255, 255, 0.25);
  }
  .confirm .btn.ghost:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.08);
  }
  .confirm .btn.danger {
    background: var(--panel-on);
    border-color: var(--panel-on);
    color: var(--panel-on-fg);
  }
</style>
