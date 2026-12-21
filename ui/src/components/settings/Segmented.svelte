<script lang="ts" generics="T extends string">
  /**
   * Segmented choice (a radio group): one tab stop, arrow keys move and select, like native
   * radios. Arrow keys are consumed here so the app's seek / volume shortcuts don't fire.
   */
  let {
    options,
    value,
    onchange,
    labelledby,
    describedby,
  }: {
    options: ReadonlyArray<{ value: T; label: string }>;
    value: T;
    onchange: (next: T) => void;
    labelledby: string;
    describedby?: string | undefined;
  } = $props();

  let root: HTMLDivElement | undefined = $state();

  function onKeyDown(e: KeyboardEvent) {
    const back = e.key === 'ArrowLeft' || e.key === 'ArrowUp';
    const fwd = e.key === 'ArrowRight' || e.key === 'ArrowDown';
    if (!back && !fwd && e.key !== 'Home' && e.key !== 'End') return;
    e.preventDefault();
    const i = options.findIndex((o) => o.value === value);
    const n = options.length;
    const next = e.key === 'Home' ? 0 : e.key === 'End' ? n - 1 : (i + (fwd ? 1 : -1) + n) % n;
    const opt = options[next];
    if (!opt) return;
    onchange(opt.value);
    queueMicrotask(() => root?.querySelectorAll<HTMLElement>('[role="radio"]')[next]?.focus());
  }
</script>

<div
  class="seg"
  role="radiogroup"
  aria-labelledby={labelledby}
  aria-describedby={describedby}
  tabindex="-1"
  bind:this={root}
  onkeydown={onKeyDown}
>
  {#each options as o (o.value)}
    <button
      type="button"
      role="radio"
      class="opt"
      aria-checked={o.value === value}
      tabindex={o.value === value ? 0 : -1}
      onclick={() => onchange(o.value)}
    >
      {o.label}
    </button>
  {/each}
</div>

<style>
  .seg {
    display: inline-flex;
    flex-wrap: wrap;
    padding: 3px;
    gap: 2px;
    border: 1px solid var(--s-line-strong);
    border-radius: var(--radius-pill);
  }
  .opt {
    min-height: 32px;
    padding: 0 14px;
    border-radius: var(--radius-pill);
    font-size: var(--text-sm);
    font-weight: 500;
    color: inherit;
    transition:
      background-color var(--dur-2) var(--ease-out),
      color var(--dur-2) var(--ease-out);
  }
  .opt:hover {
    background: var(--s-hover);
  }
  .opt[aria-checked='true'] {
    background: var(--s-ink);
    color: var(--s-paper);
  }
  .opt:focus-visible {
    border-radius: var(--radius-pill);
  }
</style>
