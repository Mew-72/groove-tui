<script lang="ts">
  /**
   * A small "lyrics earlier / later" stepper. Positive values delay the lyrics (use it when
   * lines light up before the singer). Used under the lyrics (per song) and in Settings (all songs).
   */
  import { formatOffset, OFFSET_MAX_MS, OFFSET_STEP_MS } from '../../lib/lyric-offset';

  let {
    value,
    onchange,
    label = 'Lyrics timing',
    labelledby,
  }: {
    value: number;
    onchange: (ms: number) => void;
    label?: string;
    labelledby?: string;
  } = $props();

  function step(dir: 1 | -1, e: MouseEvent) {
    onchange(value + dir * OFFSET_STEP_MS * (e.shiftKey ? 5 : 1));
  }
</script>

<span class="timing" role="group" aria-label={labelledby ? undefined : label} aria-labelledby={labelledby}>
  <button
    type="button"
    class="step"
    title="Show lyrics earlier (Shift: 0.5 s)"
    aria-label="Lyrics earlier"
    disabled={value <= -OFFSET_MAX_MS}
    onclick={(e) => step(-1, e)}>&minus;</button
  >
  <output class="val" aria-live="polite">{formatOffset(value)}</output>
  <button
    type="button"
    class="step"
    title="Show lyrics later (Shift: 0.5 s)"
    aria-label="Lyrics later"
    disabled={value >= OFFSET_MAX_MS}
    onclick={(e) => step(1, e)}>+</button
  >
  <button type="button" class="reset" title="Back to 0" disabled={value === 0} onclick={() => onchange(0)}>Reset</button>
</span>

<style>
  .timing {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs, 12px);
    color: var(--np-fg-muted, currentColor);
  }
  .step,
  .reset {
    min-width: 28px;
    height: 28px;
    padding: 0 8px;
    border: 1px solid color-mix(in oklab, currentColor 30%, transparent);
    border-radius: var(--radius-pill, 999px);
    color: inherit;
    font: inherit;
    font-weight: 600;
    background: transparent;
    cursor: pointer;
    transition: background-color 120ms ease;
  }
  .step:hover:not(:disabled),
  .reset:hover:not(:disabled) {
    background: color-mix(in oklab, currentColor 10%, transparent);
  }
  .step:disabled,
  .reset:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .val {
    min-width: 5ch;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
</style>
