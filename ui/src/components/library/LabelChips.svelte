<script lang="ts" generics="T extends string">
  /**
   * Poster-style choice row for the Library (sorts, date ranges): a tracked caption, then the
   * options as tiny tracked labels; the chosen one is underlined with an accent dot.
   * A radiogroup; each option is a radio button.
   */
  let {
    caption,
    label,
    options,
    labels,
    value,
    onselect,
  }: {
    /** Visible caption before the options (e.g. "Sort"); omitted when empty. */
    caption?: string;
    /** Accessible name of the group. */
    label: string;
    options: readonly T[];
    labels: Record<T, string>;
    value: T;
    onselect: (v: T) => void;
  } = $props();
</script>

<div class="chips" role="radiogroup" aria-label={label}>
  {#if caption}<span class="poster-label caption">{caption}</span>{/if}
  {#each options as o (o)}
    <button type="button" class="chip" class:on={value === o} role="radio" aria-checked={value === o} onclick={() => onselect(o)}>
      {labels[o]}
    </button>
  {/each}
</div>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 16px;
    min-width: 0;
  }
  .caption {
    padding-right: 14px;
    border-right: 1px solid var(--line-strong);
  }
  .chip {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 30px;
    padding: 0 1px;
    font-size: var(--text-2xs);
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: var(--fg-muted);
    transition: color var(--dur-2) var(--ease-out);
  }
  .chip:hover {
    color: var(--fg);
  }
  .chip.on {
    color: var(--fg);
  }
  .chip::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: 4px;
    height: 1px;
    background: currentColor;
    transform: scaleX(0);
    transform-origin: 0 50%;
    transition: transform var(--dur-2) var(--ease-out);
  }
  .chip.on::after {
    transform: none;
  }
  .chip.on::before {
    content: '';
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--art-accent);
  }
  .chip:focus-visible {
    border-radius: 0;
  }
  :global([data-motion='reduced']) .chip::after {
    transition: none;
  }
</style>
