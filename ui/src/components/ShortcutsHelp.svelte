<script lang="ts">
  import { SHORTCUTS } from '../lib/shortcuts';
  import Icon from './Icon.svelte';

  let { align = 'left' }: { align?: 'left' | 'right' } = $props();

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  const panelId = $props.id();

  $effect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) open = false;
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') open = false;
    };
    document.addEventListener('pointerdown', onDown);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('pointerdown', onDown);
      document.removeEventListener('keydown', onKey);
    };
  });
</script>

<div class="wrap {align}" bind:this={root}>
  <button
    class="btn"
    aria-label="Keyboard shortcuts"
    aria-expanded={open}
    aria-controls={panelId}
    title="Keyboard shortcuts (?)"
    onclick={() => (open = !open)}
  >
    <Icon name="keyboard" size={19} />
  </button>
  <div class="panel" class:open id={panelId} inert={!open}>
    <p class="caps">Shortcuts</p>
    <dl>
      {#each SHORTCUTS as s (s.keys)}
        <dt><kbd>{s.keys}</kbd></dt>
        <dd>{s.action}</dd>
      {/each}
    </dl>
  </div>
</div>

<style>
  .wrap {
    position: relative;
  }
  .btn {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .btn:hover {
    transform: scale(1.1);
  }
  .btn:focus-visible {
    border-radius: 50%;
  }
  .panel {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 30;
    width: 280px;
    padding: 14px 16px;
    border-radius: var(--radius-m);
    background: var(--panel);
    color: var(--panel-fg);
    box-shadow: 0 24px 48px -16px rgba(0, 0, 0, 0.5);
    opacity: 0;
    transform: translateY(-6px) scale(0.98);
    transform-origin: 0 0;
    pointer-events: none;
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-3) var(--ease-out);
  }
  .right .panel {
    left: auto;
    right: 0;
    transform-origin: 100% 0;
  }
  .panel.open {
    opacity: 1;
    transform: none;
    pointer-events: auto;
  }
  .caps {
    margin: 0 0 10px;
    color: var(--panel-muted);
    font-size: 10px;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 7px 14px;
    margin: 0;
    font-size: 13px;
  }
  dt,
  dd {
    margin: 0;
  }
  kbd {
    font-family: inherit;
    font-size: 11.5px;
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid rgba(255, 255, 255, 0.25);
    white-space: nowrap;
  }
</style>
