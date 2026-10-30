<script lang="ts">
  import { cleanTitle, formatTime } from '../lib/format';
  import { player } from '../lib/stores/player.svelte';
  import { ui } from '../lib/stores/ui.svelte';
  import Icon from './Icon.svelte';

  let { align = 'left' }: { align?: 'left' | 'right' } = $props();

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let trigger: HTMLButtonElement | undefined = $state();
  const panelId = $props.id();

  $effect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) open = false;
    };
    document.addEventListener('pointerdown', onDown);
    return () => document.removeEventListener('pointerdown', onDown);
  });

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape' && open) {
      open = false;
      trigger?.focus();
      e.stopPropagation();
    }
  }

  function openPlayer() {
    open = false;
    ui.go('now');
  }
</script>

<div class="dropdown {align}" bind:this={root} onkeydown={onKeyDown} role="presentation">
  <button
    class="trigger"
    bind:this={trigger}
    aria-expanded={open}
    aria-controls={panelId}
    onclick={() => (open = !open)}
  >
    <span>Currently playing</span>
    {#if player.queue.length > 0}<span class="count" aria-label="{player.queue.length} queued">{player.queue.length}</span>{/if}
    <span class="chev" class:flip={open}><Icon name="chevronDown" size={16} /></span>
  </button>

  <div class="panel" class:open id={panelId} inert={!open} aria-label="Queue">
    <p class="label caps">Now</p>
    {#if player.track}
      <button class="item current" onclick={openPlayer}>
        <span class="name">{cleanTitle(player.track.title)}</span>
        <span class="sub">{player.track.artists}</span>
      </button>
    {:else}
      <p class="empty">Nothing yet.</p>
    {/if}

    <p class="label caps">Up next</p>
    {#if player.queue.length > 0}
      <ol class="list">
        {#each player.queue as t, i (t.id + i)}
          <li class="item" style:--i={i}>
            <span class="idx">{i + 1}</span>
            <span class="name">{cleanTitle(t.title)}</span>
            <span class="dur">{formatTime(t.duration_secs)}</span>
          </li>
        {/each}
      </ol>
    {:else}
      <p class="empty">Queue is empty. Use <Icon name="plus" size={13} /> on a result to add one.</p>
    {/if}

    <div class="row">
      <button class="mini" onclick={() => player.previous()} disabled={!player.track}>
        <Icon name="prev" size={14} /> Previous
      </button>
      <button class="mini" onclick={() => player.next()} disabled={player.queue.length === 0}>
        Next <Icon name="next" size={14} />
      </button>
    </div>
  </div>
</div>

<style>
  .dropdown {
    position: relative;
    width: max-content;
  }
  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 6px 0 2px;
    font-size: 14px;
    font-weight: 500;
    letter-spacing: -0.01em;
    border-radius: var(--radius-s);
  }
  .count {
    display: grid;
    place-items: center;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: var(--radius-pill);
    background: var(--fg);
    color: var(--bg);
    font-size: 11px;
    font-weight: 700;
  }
  .chev {
    transition: transform var(--dur-3) var(--ease-spring);
  }
  .chev.flip {
    transform: rotate(180deg);
  }
  .panel {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 20;
    width: 320px;
    max-height: 360px;
    overflow: auto;
    padding: 12px;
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
  .label {
    margin: 8px 4px 6px;
    color: var(--panel-muted);
    font-size: 10px;
  }
  .label:first-child {
    margin-top: 2px;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .item {
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: 10px;
    align-items: baseline;
    width: 100%;
    padding: 7px 8px;
    border-radius: var(--radius-s);
    text-align: left;
    font-size: 13px;
  }
  .item.current {
    grid-template-columns: 1fr;
    gap: 0;
    background: rgba(255, 255, 255, 0.06);
    transition: transform var(--dur-2) var(--ease-out);
  }
  .item.current:hover {
    transform: translateX(3px);
  }
  .open .list .item {
    animation: in var(--dur-3) var(--ease-out) both;
    animation-delay: calc(var(--i) * 30ms);
  }
  .idx,
  .dur {
    color: var(--panel-muted);
    font-variant-numeric: tabular-nums;
    font-size: 11.5px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  .sub {
    color: var(--panel-muted);
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .empty {
    margin: 0 4px 4px;
    font-size: 12.5px;
    color: var(--panel-muted);
  }
  .empty :global(svg) {
    display: inline-block;
    vertical-align: -2px;
  }
  .row {
    display: flex;
    justify-content: space-between;
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px solid rgba(255, 255, 255, 0.1);
  }
  .mini {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border-radius: var(--radius-pill);
    font-size: 12px;
    color: var(--panel-fg);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .mini:hover:not(:disabled) {
    transform: scale(1.04);
    background: rgba(255, 255, 255, 0.08);
  }
  .mini:disabled {
    opacity: 0.35;
  }
  @keyframes in {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
