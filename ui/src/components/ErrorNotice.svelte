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
  <p class="kicker"><span class="icon"><Icon name="alert" size={13} /></span>{context} · Notice</p>
  <strong class="heading">{heading}</strong>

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
    --n-ink: var(--art-ink);
    --n-muted: color-mix(in oklab, var(--art-ink) 66%, transparent);
    --n-line: color-mix(in oklab, var(--art-ink) 34%, transparent);
    display: grid;
    gap: var(--space-2);
    padding: var(--space-4) var(--space-4) var(--space-4) calc(var(--space-4) + 2px);
    border-radius: 0;
    background: color-mix(in oklab, var(--danger) 7%, var(--art-paper));
    border: 1px solid var(--n-line);
    box-shadow: inset 3px 0 0 var(--danger);
    font-size: 13.5px;
    color: var(--n-ink);
    animation: rise var(--dur-3) var(--ease-out) both;
  }
  .compact {
    padding: var(--space-3) var(--space-3) var(--space-3) calc(var(--space-3) + 2px);
    font-size: var(--text-sm);
  }
  .kicker {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-2xs);
    font-weight: 500;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }
  .heading {
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: 22px;
    line-height: 1.1;
  }
  .compact .heading {
    font-size: 18px;
  }
  .icon {
    display: inline-flex;
    color: var(--danger);
  }
  p,
  ol {
    margin: 0;
    color: var(--n-muted);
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
    border-radius: 0;
    border: 1px solid color-mix(in oklab, var(--art-ink) 18%, transparent);
    color: var(--n-ink);
  }
  details {
    color: var(--n-muted);
    font-size: var(--text-xs);
  }
  summary {
    cursor: pointer;
    width: max-content;
    font-size: var(--text-2xs);
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }
  pre {
    margin: 6px 0 0;
    white-space: pre-wrap;
    word-break: break-word;
    font-family: 'Cascadia Mono', ui-monospace, monospace;
    font-size: var(--text-xs);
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
    border-radius: 0;
    border: 1px solid var(--n-line);
    font-size: var(--text-2xs);
    font-weight: 500;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    transition:
      background-color var(--dur-1),
      border-color var(--dur-1);
  }
  .btn.solid {
    background: var(--n-ink);
    color: var(--art-paper);
    border-color: var(--n-ink);
  }
  .btn:hover {
    border-color: var(--n-ink);
    background: color-mix(in oklab, var(--art-ink) 7%, transparent);
  }
  .btn.solid:hover {
    background: color-mix(in oklab, var(--art-ink) 86%, var(--art-paper));
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
