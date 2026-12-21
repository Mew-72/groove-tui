<script lang="ts">
  /**
   * One setting: label and hint on the left, its control on the right (stacked when narrow),
   * a hairline above. The control snippet receives the label / hint ids for aria wiring.
   */
  import type { Snippet } from 'svelte';

  let {
    label,
    hint,
    control,
  }: {
    label: string;
    hint?: string;
    control: Snippet<[{ labelId: string; hintId: string | undefined }]>;
  } = $props();

  const id = $props.id();
  const labelId = `${id}-label`;
  const hintId = $derived(hint ? `${id}-hint` : undefined);
</script>

<div class="row">
  <div class="text">
    <span class="label" id={labelId}>{label}</span>
    {#if hint}<span class="hint" id={hintId}>{hint}</span>{/if}
  </div>
  <div class="control">{@render control({ labelId, hintId })}</div>
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-3) var(--space-5);
    padding: var(--space-4) 0;
    border-top: 1px solid var(--s-line);
  }
  .text {
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .label {
    font-size: var(--text-md);
    font-weight: 550;
    line-height: 1.3;
  }
  .hint {
    max-width: 52ch;
    font-size: var(--text-sm);
    line-height: 1.45;
    color: var(--s-muted);
  }
  .control {
    display: flex;
    justify-content: flex-end;
    min-width: 0;
  }
  @container settings (max-width: 520px) {
    .row {
      grid-template-columns: minmax(0, 1fr);
    }
    .control {
      justify-content: flex-start;
    }
  }
</style>
