<script lang="ts">
  /** On/off switch for a settings row (role="switch"; Space / Enter / click flip it). */
  let {
    checked,
    onchange,
    labelledby,
    describedby,
    disabled = false,
  }: {
    checked: boolean;
    onchange: (next: boolean) => void;
    labelledby: string;
    describedby?: string | undefined;
    disabled?: boolean;
  } = $props();
</script>

<button
  type="button"
  class="switch"
  class:on={checked}
  role="switch"
  aria-checked={checked}
  aria-labelledby={labelledby}
  aria-describedby={describedby}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span class="state" aria-hidden="true">{checked ? 'On' : 'Off'}</span>
  <span class="track" aria-hidden="true"><span class="knob"></span></span>
</button>

<style>
  .switch {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
    padding: 0 2px 0 8px;
    border-radius: var(--radius-pill);
    color: inherit;
  }
  .switch:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .state {
    min-width: 2.2em;
    text-align: right;
    font-size: var(--text-sm);
    font-weight: 500;
    color: var(--s-muted);
  }
  .track {
    position: relative;
    width: 40px;
    height: 22px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--s-line-strong);
    transition:
      background-color var(--dur-2) var(--ease-out),
      border-color var(--dur-2) var(--ease-out);
  }
  .on .track {
    background: var(--s-ink);
    border-color: var(--s-ink);
  }
  .knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--s-ink);
    transition:
      transform var(--dur-2) var(--ease-out),
      background-color var(--dur-2) var(--ease-out);
  }
  .on .knob {
    background: var(--s-paper);
    transform: translateX(18px);
  }
  :global([data-motion='reduced']) .track,
  :global([data-motion='reduced']) .knob {
    transition: none;
  }
</style>
