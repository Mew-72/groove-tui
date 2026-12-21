<script lang="ts">
  /**
   * In-app "Reduce motion" switch. Reads/writes `ui.reducedMotion` via the ui store, which
   * persists the choice in localStorage (`groove.motion`) and falls back to the OS
   * `prefers-reduced-motion` setting when the user has not chosen.
   *
   * variant="row"  : labelled switch for a menu / settings list (default).
   * variant="icon" : 36px round icon button for a toolbar, next to ThemeButton.
   */
  import { ui } from '../lib/stores/ui.svelte';
  import Icon from './Icon.svelte';

  let { variant = 'row' }: { variant?: 'row' | 'icon' } = $props();

  const on = $derived(ui.reducedMotion);
  const hint = $derived(
    ui.motionPref === 'system' ? 'Following your system setting' : on ? 'On for this app' : 'Off for this app',
  );
</script>

{#if variant === 'icon'}
  <button
    class="icon-btn"
    class:on
    aria-label="Reduce motion"
    aria-pressed={on}
    title="Reduce motion: {on ? 'on' : 'off'}"
    onclick={() => ui.toggleReducedMotion()}
  >
    <Icon name="motion" size={19} />
  </button>
{:else}
  <button class="row" role="switch" aria-checked={on} onclick={() => ui.toggleReducedMotion()}>
    <span class="ico"><Icon name="motion" size={18} /></span>
    <span class="text">
      <span class="label">Reduce motion</span>
      <span class="hint">{hint}</span>
    </span>
    <span class="track" class:on aria-hidden="true"><span class="knob"></span></span>
  </button>
{/if}

<style>
  .icon-btn {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    color: var(--fg);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .icon-btn:hover {
    transform: scale(1.1);
  }
  .icon-btn.on {
    background: var(--surface-hover);
  }
  .icon-btn:focus-visible {
    border-radius: 50%;
  }

  .row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    min-height: 44px;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-control);
    text-align: left;
    transition: background var(--dur-2) var(--ease-out);
  }
  .row:hover {
    background: var(--surface-hover);
  }
  .ico {
    color: var(--fg-muted);
  }
  .text {
    display: grid;
    min-width: 0;
    line-height: 1.25;
  }
  .label {
    font-size: var(--text-sm);
    font-weight: 550;
  }
  .hint {
    font-size: var(--text-xs);
    color: var(--fg-muted);
  }
  .track {
    position: relative;
    width: 34px;
    height: 20px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--line-strong);
    background: var(--surface);
    transition: background var(--dur-2) var(--ease-out);
  }
  .track.on {
    background: var(--fg);
    border-color: var(--fg);
  }
  .knob {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--fg);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .track.on .knob {
    background: var(--bg);
    transform: translateX(14px);
  }
</style>
