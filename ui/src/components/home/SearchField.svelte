<script lang="ts">
  import { search } from '../../lib/stores/search.svelte';
  import Icon from '../Icon.svelte';

  let { input = $bindable() }: { input?: HTMLInputElement } = $props();
  const fieldId = $props.id();

  function submit(e: SubmitEvent) {
    e.preventDefault();
    void search.run();
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      if (search.query) search.query = '';
      else input?.blur();
      e.stopPropagation();
    }
  }
</script>

<form class="field" class:filled={search.query.length > 0} role="search" onsubmit={submit}>
  <label class="sr-only" for={fieldId}>Search songs and videos</label>
  <input
    id={fieldId}
    bind:this={input}
    bind:value={search.query}
    type="search"
    placeholder="Search a song…"
    autocomplete="off"
    spellcheck="false"
    enterkeyhint="search"
    onkeydown={onKeyDown}
  />
  <button type="button" class="clear" aria-label="Clear search" tabindex={search.query ? 0 : -1} onclick={() => { search.query = ''; input?.focus(); }}>
    <Icon name="close" size={20} />
  </button>
  <button type="submit" class="go" aria-label="Search" disabled={search.status === 'loading'}>
    <span class="go-icon" class:busy={search.status === 'loading'}><Icon name="search" size={24} stroke={2} /></span>
  </button>
  <span class="underline" aria-hidden="true"></span>
  <span class="underline active" aria-hidden="true"></span>
</form>
<p class="help">Press <kbd>Enter</kbd> to search · <kbd>/</kbd> to jump here</p>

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
    height: 64px;
    padding: 0;
    border: 0;
    background: transparent;
    font-size: clamp(30px, 3.4vw, 46px);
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
  .go:hover:not(:disabled) {
    transform: scale(1.06) rotate(-8deg);
  }
  .go:active:not(:disabled) {
    transform: scale(0.92);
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
    bottom: -2px;
    height: 2px;
    background: var(--line);
    pointer-events: none;
  }
  .underline.active {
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
