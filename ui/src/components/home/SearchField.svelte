<script lang="ts">
  import { search } from '../../lib/stores/search.svelte';
  import { shortcutsHelp } from '../../lib/stores/shortcuts-help.svelte';
  import Icon from '../Icon.svelte';

  let {
    input = $bindable(),
    help = true,
    placeholder = 'Search a song…',
  }: { input?: HTMLInputElement; help?: boolean; placeholder?: string } = $props();
  const fieldId = $props.id();

  function submit(e: SubmitEvent) {
    e.preventDefault();
    void search.run();
  }

  // The X is the one way to clear: it empties the field and the results together.
  const clearable = $derived(search.query.length > 0 || search.status !== 'idle');

  function clear() {
    search.clear();
    input?.focus();
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      if (clearable) search.clear();
      else input?.blur();
      e.stopPropagation();
    }
  }
</script>

<form class="field" class:filled={clearable} role="search" onsubmit={submit}>
  <label class="sr-only" for={fieldId}>Search songs and videos</label>
  <input
    id={fieldId}
    bind:this={input}
    bind:value={search.query}
    type="search"
    {placeholder}
    autocomplete="off"
    spellcheck="false"
    enterkeyhint="search"
    onkeydown={onKeyDown}
  />
  <button
    type="button"
    class="clear"
    aria-label="Clear search and results"
    title="Clear search (Esc)"
    tabindex={clearable ? 0 : -1}
    aria-hidden={!clearable}
    onclick={clear}
  >
    <Icon name="close" size={20} />
  </button>
  <button type="submit" class="go" aria-label="Search" title="Search" disabled={search.status === 'loading'}>
    <span class="go-icon" class:busy={search.status === 'loading'}><Icon name="search" size={24} stroke={2} /></span>
  </button>
  <span class="underline" aria-hidden="true"></span>
  <span class="underline active" aria-hidden="true"></span>
</form>
{#if help}
  <p class="help">
    Press <kbd>Enter</kbd> to search · <kbd>/</kbd> to jump here · <kbd>Esc</kbd> to clear ·
    <button type="button" class="help-link" onclick={() => shortcutsHelp.show()}><kbd>?</kbd> all shortcuts</button>
  </p>
{/if}

<style>
  .field {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: var(--field-h, 56px);
    padding: 0;
    border: 0;
    background: transparent;
    font-size: var(--field-size, clamp(24px, 2.6vw, 38px));
    font-weight: 500;
    letter-spacing: var(--tracking-tight);
    color: var(--fg);
  }
  input::placeholder {
    color: var(--fg-faint);
  }
  input::-webkit-search-cancel-button {
    appearance: none;
  }
  input:focus-visible {
    outline: none;
  }
  .clear,
  .go {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    flex: none;
    transition:
      transform var(--dur-2) var(--ease-spring),
      opacity var(--dur-2);
  }
  .clear {
    color: var(--fg-muted);
    opacity: 0;
    transform: scale(0.6);
    pointer-events: none;
  }
  .filled .clear {
    opacity: 1;
    transform: none;
    pointer-events: auto;
  }
  .go {
    background: var(--fg);
    color: var(--bg);
  }
  @media (hover: hover) and (pointer: fine) {
    .go:hover:not(:disabled) {
      transform: translateY(-1px) rotate(-8deg);
    }
  }
  .go:active:not(:disabled) {
    transform: translateY(1px) scale(0.985);
  }
  .clear:focus-visible,
  .go:focus-visible {
    border-radius: 50%;
  }
  .go-icon.busy {
    animation: bob 0.8s ease-in-out infinite;
  }
  .underline {
    position: absolute;
    left: 0;
    right: 0;
    bottom: -1px;
    height: 1px;
    background: var(--line-strong);
    pointer-events: none;
  }
  .underline.active {
    height: 2px;
    bottom: -2px;
    background: var(--fg);
    transform: scaleX(0);
    transform-origin: 0 50%;
    transition: transform var(--dur-3) var(--ease-out);
  }
  .field:focus-within .underline.active {
    transform: scaleX(1);
  }
  .help {
    margin: 8px 0 0;
    font-size: 12px;
    color: var(--fg-faint);
  }
  .help-link {
    display: inline;
    padding: 0;
    color: inherit;
    font: inherit;
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 3px;
  }
  .help-link:hover {
    color: var(--fg);
  }
  kbd {
    font-family: inherit;
    font-size: 11px;
    padding: 1px 5px;
    border: 1px solid var(--line-strong);
    border-radius: 4px;
    color: var(--fg-muted);
  }
  @keyframes bob {
    50% {
      transform: translateY(-2px) scale(0.9);
    }
  }
</style>
