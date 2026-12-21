<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import Icon from '../Icon.svelte';
  import SettingRow from './SettingRow.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import type { SettingsSectionInfo } from './sections';

  let { info }: { info: SettingsSectionInfo } = $props();
  let loading = $state(false);
  let status = $state<string | null>(null);
  let error = $state<string | null>(null);

  async function exportCookies() {
    loading = true;
    error = null;
    status = null;
    try {
      const result = await invoke<{ message: string }>('export_youtube_cookies');
      status = result.message;
      setTimeout(() => (status = null), 6000);
    } catch (err) {
      error = String(err);
      setTimeout(() => (error = null), 8000);
    } finally {
      loading = false;
    }
  }
</script>

<SettingsSection {info}>
  <SettingRow
    label="Export YouTube cookies"
    hint="Exports cookies from your browser to tools/cookies.txt. Use this when YouTube asks 'confirm you're not a bot' and search fails. Works with Firefox, Chrome, Edge, and Brave."
  >
    {#snippet control({ labelId, hintId })}
      <div class="cookie-control">
        <button
          type="button"
          class="export-btn"
          disabled={loading}
          aria-labelledby={labelId}
          aria-describedby={hintId}
          onclick={exportCookies}
        >
          {#if loading}
            <Icon name="clock" size={16} />
          {:else}
            <Icon name="plus" size={16} />
          {/if}
          <span>{loading ? 'Exporting…' : 'Export Cookies'}</span>
        </button>
        {#if status}
          <div class="status success" role="status" aria-live="polite">
            <Icon name="check" size={14} />
            {status}
          </div>
        {/if}
        {#if error}
          <div class="status error" role="status" aria-live="polite">
            <Icon name="alert" size={14} />
            {error}
          </div>
        {/if}
      </div>
    {/snippet}
  </SettingRow>

  <SettingRow
    label="Manual setup"
    hint="Alternatively, export cookies.txt from your browser's privacy settings (DevTools > Application > Cookies) and place it in the tools/ folder next to yt-dlp.exe."
  >
    {#snippet control()}
      <a href="https://github.com/yt-dlp/yt-dlp?tab=readme-ov-file#how-do-i-set-custom-http-headers" target="_blank" rel="noopener noreferrer" class="link">
        <Icon name="arrowUpRight" size={14} />
        <span>yt-dlp cookies docs</span>
      </a>
    {/snippet}
  </SettingRow>
</SettingsSection>

<style>
  .cookie-control {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    align-items: flex-start;
  }

  .export-btn {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    padding: 0 14px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--s-line-strong);
    background: var(--s-paper);
    color: inherit;
    font-size: var(--text-sm);
    font-weight: 500;
    cursor: pointer;
    transition:
      background-color var(--dur-2) var(--ease-out),
      border-color var(--dur-2) var(--ease-out),
      opacity var(--dur-2) var(--ease-out);
  }

  .export-btn:hover {
    background: var(--s-hover);
  }

  .export-btn:active {
    background: color-mix(in oklab, var(--s-ink) 14%, transparent);
  }

  .export-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .export-btn:focus-visible {
    border-radius: var(--radius-pill);
  }

  .status {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-radius: 6px;
    font-size: var(--text-sm);
    line-height: 1.4;
    animation: slideIn var(--dur-2) var(--ease-out);
  }

  .status.success {
    background: color-mix(in oklab, #4ade80 30%, transparent);
    color: #166534;
  }

  .status.error {
    background: color-mix(in oklab, #f87171 30%, transparent);
    color: #7f1d1d;
  }

  .link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 0 2px;
    border-radius: 4px;
    color: var(--s-accent);
    text-decoration: none;
    font-size: var(--text-sm);
    cursor: pointer;
    transition:
      background-color var(--dur-2) var(--ease-out),
      text-decoration var(--dur-2) var(--ease-out);
  }

  .link:hover {
    text-decoration: underline;
    background: color-mix(in oklab, var(--s-accent) 7%, transparent);
  }

  .link:focus-visible {
    border-radius: 4px;
  }

  @keyframes slideIn {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  :global([data-motion='reduced']) .status {
    animation: none;
  }
</style>
