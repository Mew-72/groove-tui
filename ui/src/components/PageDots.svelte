<script lang="ts">
  import { PAGE_LABELS, PAGES, ui } from '../lib/stores/ui.svelte';
  import Icon from './Icon.svelte';

  const index = $derived(PAGES.indexOf(ui.page));
</script>

<nav class="dots" aria-label="Pages">
  <button
    class="chev"
    aria-label="Previous page"
    disabled={index === 0}
    onclick={() => ui.go(PAGES[Math.max(0, index - 1)]!)}
  >
    <Icon name="chevronUp" size={18} stroke={2.2} />
  </button>
  <ol>
    {#each PAGES as page (page)}
      <li>
        <button
          class="dot"
          class:active={ui.page === page}
          aria-label={PAGE_LABELS[page]}
          aria-current={ui.page === page ? 'page' : undefined}
          onclick={() => ui.go(page)}
        ><span></span></button>
      </li>
    {/each}
  </ol>
  <button
    class="chev"
    aria-label="Next page"
    disabled={index === PAGES.length - 1}
    onclick={() => ui.go(PAGES[Math.min(PAGES.length - 1, index + 1)]!)}
  >
    <Icon name="chevronDown" size={18} stroke={2.2} />
  </button>
</nav>

<style>
  .dots {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }
  .dot {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
  }
  .dot span {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--fg);
    opacity: 0.25;
    transform: scale(0.8);
    transition:
      transform var(--dur-3) var(--ease-spring),
      opacity var(--dur-2);
  }
  .dot:hover span {
    opacity: 0.55;
  }
  .dot.active span {
    opacity: 1;
    transform: scale(1.25);
  }
  .dot:focus-visible {
    border-radius: 50%;
  }
  .chev {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    color: var(--fg);
    transition:
      transform var(--dur-2) var(--ease-spring),
      opacity var(--dur-2);
  }
  .chev:hover:not(:disabled) {
    transform: scale(1.15);
  }
  .chev:disabled {
    opacity: 0.2;
  }
</style>
