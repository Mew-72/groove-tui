<script lang="ts">
  import type { IpcError } from '../lib/ipc';
  import Icon from './Icon.svelte';

  interface Props {
    error: IpcError;
    /** What failed, e.g. "Search" or "Playback". */
    context: string;
    onretry?: () => void;
    ondismiss?: () => void;
    compact?: boolean;
  }
  let { error, context, onretry, ondismiss, compact = false }: Props = $props();

  const heading = $derived(
    error.kind === 'bot_check'
      ? 'YouTube wants to check you’re not a bot'
      : error.kind === 'network'
        ? 'Can’t reach YouTube'
        : `${context} failed`,
  );
</script>

<div class="notice" class:compact role="alert">
  <div class="head">
    <span class="icon"><Icon name="alert" size={18} /></span>
    <strong>{heading}</strong>
  </div>

  {#if error.kind === 'bot_check'}
    <ol class="steps">
      <li>Wait a minute and retry. The check often clears by itself.</li>
      <li>Close your browser completely (including background windows), then retry so its cookies can be read.</li>
      <li>
        Still blocked? Export your YouTube cookies from a signed-in browser with a “cookies.txt” extension and save
        the file as <code>tools/cookies.txt</code>, next to <code>yt-dlp.exe</code>.
      </li>
    </ol>
  {:else if error.kind === 'network'}
    <p>Check your internet connection, then retry.</p>
  {:else}
    <p>Something went wrong. Retrying usually helps.</p>
  {/if}

  {#if !compact}
    <details>
      <summary>Details</summary>
      <pre>{error.message}</pre>
    </details>
  {/if}

  {#if onretry || ondismiss}
    <div class="actions">
      {#if onretry}
        <button class="btn solid" onclick={onretry}><Icon name="retry" size={16} /> Retry</button>
      {/if}
      {#if ondismiss}
        <button class="btn" onclick={ondismiss}>Dismiss</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .notice {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-4);
    border-radius: var(--radius-m);
    background: var(--danger-bg);
    border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
    font-size: 13.5px;
    color: var(--fg);
    animation: rise var(--dur-3) var(--ease-out) both;
  }
  .compact {
    padding: var(--space-3);
    font-size: 12.5px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: 14.5px;
  }
  .icon {
    color: var(--danger);
  }
  p,
  ol {
    margin: 0;
    color: var(--fg-muted);
  }
  ol {
    padding-left: 1.25em;
    display: grid;
    gap: 4px;
  }
  code {
    font-family: 'Cascadia Mono', ui-monospace, monospace;
    font-size: 0.92em;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--surface-hover);
    color: var(--fg);
  }
  details {
    color: var(--fg-faint);
    font-size: 12px;
  }
  summary {
    cursor: pointer;
    width: max-content;
    border-radius: 4px;
  }
  pre {
    margin: 6px 0 0;
    white-space: pre-wrap;
    word-break: break-word;
    font-family: 'Cascadia Mono', ui-monospace, monospace;
    font-size: 11.5px;
    max-height: 120px;
    overflow: auto;
  }
  .actions {
    display: flex;
    gap: var(--space-2);
    margin-top: 2px;
  }
  .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 14px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--pill-line);
    font-size: 13px;
    font-weight: 500;
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .btn.solid {
    background: var(--pill-solid-bg);
    color: var(--pill-solid-fg);
    border-color: transparent;
  }
  .btn:hover {
    transform: translateY(-1px);
  }
  .btn:active {
    transform: scale(0.96);
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
