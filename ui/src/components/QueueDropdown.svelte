<script lang="ts">
  import { tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { fade, fly } from 'svelte/transition';
  import { cleanTitle, formatTime } from '../lib/format';
  import { dropIndexAt, queueDuration, queueKeys } from '../lib/queue-ops';
  import { player } from '../lib/stores/player.svelte';
  import { ui } from '../lib/stores/ui.svelte';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';

  let { align = 'left' }: { align?: 'left' | 'right' } = $props();

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let trigger: HTMLButtonElement | undefined = $state();
  const panelId = $props.id();

  // Motion budget: 0 under reduced-motion disables flip/transition durations.
  const dur = $derived(ui.reducedMotion ? 0 : 1);
  const flipParams = $derived({ duration: 260 * dur });

  // History newest-first for display (store keeps it oldest-first, max 50).
  const recent = $derived([...player.history].reverse().slice(0, 6));
  const keys = $derived(queueKeys(player.queue));
  const total = $derived(queueDuration(player.queue));
  const summary = $derived(
    `${player.queue.length} ${player.queue.length === 1 ? 'song' : 'songs'}${total > 0 ? ` · ${formatTime(total)}` : ''}`,
  );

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

  // ---- drag reorder (pointer events) ---------------------------------------------------
  let dragIndex = $state<number | null>(null);
  let overIndex = $state<number | null>(null);

  function onHandleDown(e: PointerEvent, index: number) {
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragIndex = index;
    overIndex = index;
  }

  function onHandleMove(e: PointerEvent) {
    if (dragIndex === null || !root) return;
    const rows = Array.from(root.querySelectorAll<HTMLElement>('[data-qi]'), (el) => el.getBoundingClientRect());
    const i = dropIndexAt(rows, e.clientY);
    if (i >= 0) overIndex = i;
  }

  function onHandleUp(e: PointerEvent) {
    if (dragIndex === null) return;
    (e.currentTarget as HTMLElement).releasePointerCapture?.(e.pointerId);
    if (overIndex !== null && overIndex !== dragIndex) {
      void player.reorderQueue(dragIndex, overIndex);
    }
    dragIndex = null;
    overIndex = null;
  }

  // ---- keyboard reorder (Alt + ArrowUp/Down on the handle) ------------------------------
  function onHandleKey(e: KeyboardEvent, index: number) {
    const t = player.queue[index];
    if (e.key === 'ArrowUp' && index > 0) {
      e.preventDefault();
      void player.reorderQueue(index, index - 1);
      focusHandle(index - 1);
      if (t) ui.announce(`${cleanTitle(t.title)} moved to position ${index}`);
    } else if (e.key === 'ArrowDown' && index < player.queue.length - 1) {
      e.preventDefault();
      void player.reorderQueue(index, index + 1);
      focusHandle(index + 1);
      if (t) ui.announce(`${cleanTitle(t.title)} moved to position ${index + 2}`);
    } else if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      remove(index);
    }
  }

  function remove(index: number) {
    const t = player.queue[index];
    void player.removeFromQueue(index);
    if (t) ui.announce(`Removed ${cleanTitle(t.title)} from the queue`);
    // Keep keyboard focus in the list instead of dropping it to <body>.
    const n = player.queue.length - 1;
    if (n > 0) focusHandle(Math.min(index, n - 1));
    else trigger?.focus();
  }

  function focusHandle(index: number) {
    void tick().then(() => root?.querySelector<HTMLElement>(`[data-qi="${index}"] .handle`)?.focus());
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
    <span class="trigger-word">Queue</span>
    {#if player.queue.length > 0}<span class="count" aria-label="{player.queue.length} queued">{String(player.queue.length).padStart(2, '0')}</span>{/if}
    <span class="chev" class:flip={open}><Icon name="chevronDown" size={14} /></span>
  </button>

  <div class="panel grain" class:open id={panelId} inert={!open} aria-label="Queue">
    <p class="label">Now</p>
    {#if player.track}
      <button class="item current" onclick={openPlayer}>
        <span class="art"><Cover url={player.track.cover_url} cssPx={44}><Icon name="note" size={14} /></Cover></span>
        <span class="meta">
          <span class="name serif">{cleanTitle(player.track.title)}</span>
          <span class="sub">{player.track.artists}</span>
        </span>
      </button>
    {:else}
      <p class="empty">Nothing yet.</p>
    {/if}

    <div class="head-row">
      <p class="label">Up next{#if player.queue.length > 0}<span class="summary"> · {summary}</span>{/if}</p>
      {#if player.queue.length > 0}
        <div class="actions">
          <button class="chip-btn" title="Shuffle upcoming" aria-label="Shuffle upcoming" onclick={() => player.shuffleQueue()} disabled={player.queue.length < 2}>
            <Icon name="shuffle" size={14} />
          </button>
          <button class="chip-btn" title="Clear upcoming" aria-label="Clear upcoming" onclick={() => player.clearQueue()}>
            <Icon name="trash" size={14} />
          </button>
        </div>
      {/if}
    </div>

    {#if player.queue.length > 0}
      <ol class="list">
        {#each player.queue as t, i (keys[i])}
          <li
            class="item q"
            class:dragging={dragIndex === i}
            class:over-above={overIndex === i && dragIndex !== null && dragIndex > i}
            class:over-below={overIndex === i && dragIndex !== null && dragIndex < i}
            data-qi={i}
            animate:flip={flipParams}
            transition:fly={{ y: 6 * dur, duration: 200 * dur }}
          >
            <button
              class="handle"
              aria-label="{i + 1} of {player.queue.length}: {cleanTitle(t.title)}. Arrow up or down to move, Delete to remove."
              title="Drag to reorder (or arrow keys)"
              onpointerdown={(e) => onHandleDown(e, i)}
              onpointermove={onHandleMove}
              onpointerup={onHandleUp}
              onpointercancel={onHandleUp}
              onkeydown={(e) => onHandleKey(e, i)}
            >
              <span class="no" aria-hidden="true">{String(i + 1).padStart(2, '0')}</span>
              <span class="grip" aria-hidden="true"><Icon name="grip" size={15} /></span>
            </button>
            <button class="play-now" onclick={() => player.playFromQueue(i)} title="Play now">
              <span class="art"><Cover url={t.cover_url} cssPx={32}><Icon name="note" size={12} /></Cover></span>
              <span class="meta">
                <span class="name">{cleanTitle(t.title)}</span>
                <span class="sub">{t.artists}</span>
              </span>
            </button>
            <span class="dur">{formatTime(t.duration_secs)}</span>
            <button class="remove" aria-label="Remove {cleanTitle(t.title)} from the queue" title="Remove" onclick={() => remove(i)}>
              <Icon name="close" size={13} />
            </button>
          </li>
        {/each}
      </ol>
    {:else}
      <p class="empty">Queue is empty. Use <Icon name="plus" size={13} /> on a result to add one.</p>
    {/if}

    {#if recent.length > 0}
      <p class="label">Recently played</p>
      <ol class="list history">
        {#each recent as t, i (t.id + '|h' + i)}
          <li class="item h" transition:fade={{ duration: 160 * dur }}>
            <button class="play-now" onclick={() => player.play(t)} title="Play again">
              <span class="art"><Cover url={t.cover_url} cssPx={32}><Icon name="note" size={12} /></Cover></span>
              <span class="meta">
                <span class="name">{cleanTitle(t.title)}</span>
                <span class="sub">{t.artists}</span>
              </span>
            </button>
            <span class="dur">{formatTime(t.duration_secs)}</span>
          </li>
        {/each}
      </ol>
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
  .dropdown {
    --q-ink: var(--art-ink);
    --q-paper: var(--art-paper);
    --q-muted: color-mix(in oklab, var(--art-ink) 64%, transparent);
    --q-line: color-mix(in oklab, var(--art-ink) 14%, transparent);
    --q-line-strong: color-mix(in oklab, var(--art-ink) 34%, transparent);
    --q-hover: color-mix(in oklab, var(--art-ink) 7%, transparent);
  }
  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px 0 12px;
    border: 1px solid var(--q-line-strong);
    border-radius: 0;
    font-size: var(--text-2xs);
    font-weight: 500;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    transition:
      background-color var(--dur-1) var(--ease-out),
      border-color var(--dur-1) var(--ease-out);
  }
  .trigger:hover,
  .trigger[aria-expanded='true'] {
    background: var(--q-hover);
    border-color: var(--q-ink);
  }
  .count {
    padding-left: 10px;
    border-left: 1px solid var(--q-line-strong);
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.06em;
  }
  .chev {
    display: inline-flex;
    transition: transform var(--dur-3) var(--ease-out);
  }
  .chev.flip {
    transform: rotate(180deg);
  }
  .panel {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 20;
    width: min(360px, calc(100vw - 32px));
    max-height: min(480px, 70vh);
    overflow: auto;
    padding: var(--space-3) var(--space-4) var(--space-4);
    border: 1px solid var(--q-line-strong);
    border-radius: 0;
    background: var(--q-paper);
    color: var(--q-ink);
    box-shadow: 0 30px 60px -30px rgba(0, 0, 0, 0.45);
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
  /* Tiny tracked caps with a hairline under them (poster section head). */
  .label {
    margin: var(--space-4) 0 0;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--q-line-strong);
    color: var(--q-muted);
    font-size: var(--text-2xs);
    font-weight: 500;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }
  .summary {
    letter-spacing: 0.08em;
    font-variant-numeric: tabular-nums;
  }
  .label:first-child {
    margin-top: 2px;
  }
  .head-row {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--space-2);
    border-bottom: 1px solid var(--q-line-strong);
  }
  .head-row .label {
    border-bottom: 0;
  }
  .actions {
    display: flex;
    gap: 2px;
    padding-bottom: 2px;
  }
  .chip-btn {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 1px solid transparent;
    border-radius: 0;
    color: var(--q-muted);
    transition:
      color var(--dur-1),
      border-color var(--dur-1),
      background var(--dur-1);
  }
  .chip-btn:hover:not(:disabled) {
    color: var(--q-ink);
    border-color: var(--q-line-strong);
    background: var(--q-hover);
  }
  .chip-btn:disabled {
    opacity: 0.3;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .item {
    display: grid;
    gap: 10px;
    align-items: center;
    width: 100%;
    padding: 6px 0;
    border-radius: 0;
    text-align: left;
    font-size: var(--text-sm);
  }
  .list .item + .item {
    border-top: 1px solid var(--q-line);
  }
  .item.current {
    grid-template-columns: 44px minmax(0, 1fr);
    gap: 12px;
    padding: 10px 0;
    transition: background-color var(--dur-1) var(--ease-out);
  }
  .item.current:hover {
    background: var(--q-hover);
  }
  .art {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex: none;
    overflow: hidden;
    border-radius: 0;
    background: var(--q-line);
    color: var(--q-muted);
  }
  .item.current .art {
    width: 44px;
    height: 44px;
  }
  .meta {
    display: grid;
    min-width: 0;
    line-height: 1.25;
  }
  .serif {
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: var(--text-lg);
    line-height: 1.1;
  }
  /* queue row: [no./handle] [play-now (grows)] [dur] [remove] */
  .item.q {
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    gap: 6px;
  }
  .item.q.dragging {
    background: var(--q-hover);
    outline: 1px solid var(--q-line-strong);
    outline-offset: -1px;
  }
  /* Drop marker on the side the dragged row will land. */
  .item.q.over-above {
    box-shadow: inset 0 2px 0 var(--q-ink);
  }
  .item.q.over-below {
    box-shadow: inset 0 -2px 0 var(--q-ink);
  }
  .item.h {
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px;
    opacity: 0.8;
  }
  .item.h:hover {
    opacity: 1;
  }
  /* Number column; the grip replaces the number on hover / focus. */
  .handle {
    display: grid;
    place-items: center;
    width: 28px;
    height: 32px;
    color: var(--q-muted);
    cursor: grab;
    touch-action: none;
    border-radius: 0;
  }
  .handle > * {
    grid-area: 1 / 1;
  }
  .no {
    font-size: var(--text-2xs);
    letter-spacing: 0.08em;
    font-variant-numeric: tabular-nums;
  }
  .grip {
    display: inline-flex;
    opacity: 0;
  }
  .item.q:hover .no,
  .handle:focus-visible .no,
  .item.q.dragging .no {
    opacity: 0;
  }
  .item.q:hover .grip,
  .handle:focus-visible .grip,
  .item.q.dragging .grip {
    opacity: 1;
  }
  .handle:active {
    cursor: grabbing;
  }
  .handle:hover {
    color: var(--q-ink);
  }
  .play-now {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr);
    align-items: center;
    gap: 10px;
    min-width: 0;
    padding: 0;
    text-align: left;
    border-radius: 0;
  }
  .play-now:hover .name {
    text-decoration: underline;
    text-decoration-thickness: 1px;
    text-underline-offset: 3px;
  }
  .dur {
    color: var(--q-muted);
    font-variant-numeric: tabular-nums;
    font-size: var(--text-xs);
  }
  /* Always discoverable (faint), full strength on row hover/focus. */
  .remove {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 0;
    color: var(--q-muted);
    opacity: 0.45;
    transition:
      opacity var(--dur-2),
      color var(--dur-2);
  }
  .item.q:hover .remove,
  .item.q:focus-within .remove {
    opacity: 1;
  }
  .remove:hover {
    color: var(--danger);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  .sub {
    color: var(--q-muted);
    font-size: var(--text-xs);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .empty {
    margin: 0;
    padding: 10px 0;
    font-size: var(--text-sm);
    color: var(--q-muted);
  }
  .empty :global(svg) {
    display: inline-block;
    vertical-align: -2px;
  }
  .row {
    display: flex;
    justify-content: space-between;
    gap: var(--space-2);
    margin-top: var(--space-3);
    padding-top: var(--space-3);
    border-top: 1px solid var(--q-line-strong);
  }
  .mini {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 var(--space-3);
    border: 1px solid var(--q-line-strong);
    border-radius: 0;
    font-size: var(--text-2xs);
    font-weight: 500;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: var(--q-ink);
    transition:
      background-color var(--dur-1),
      border-color var(--dur-1);
  }
  .mini:hover:not(:disabled) {
    background: var(--q-hover);
    border-color: var(--q-ink);
  }
  .mini:disabled {
    opacity: 0.35;
  }
  .handle:focus-visible,
  .remove:focus-visible,
  .chip-btn:focus-visible,
  .play-now:focus-visible,
  .item.current:focus-visible,
  .mini:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: 1px;
  }
  .remove:focus-visible {
    opacity: 1;
  }
  @media (hover: none) {
    .remove {
      opacity: 1;
    }
  }
  /* Short screens: let the panel use more of the height. */
  @media (max-height: 640px) {
    .panel {
      max-height: calc(100vh - 96px);
    }
  }
</style>
