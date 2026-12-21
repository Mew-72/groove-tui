<script lang="ts">
  /**
   * "Up next" view for the deck's flexible region: the whole upcoming queue (scrolls), then
   * the last 3 history items as "Played before". Rows are flat; selected/hover is one tone
   * step, never a shadow. Click a row to jump to it; drag the grip (or Arrow up/down on it)
   * to reorder; the x removes it. History rows replay.
   */
  import { tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { cleanTitle, formatTime } from '../../lib/format';
  import { dropIndexAt, queueDuration, queueKeys } from '../../lib/queue-ops';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';

  const upNext = $derived(player.queue);
  const keys = $derived(queueKeys(player.queue));
  const total = $derived(queueDuration(player.queue));
  // History is oldest-first; show the most recent 3, newest first.
  const before = $derived([...player.history].reverse().slice(0, 3));
  const flipParams = $derived({ duration: ui.reducedMotion ? 0 : 240 });

  let list: HTMLOListElement | undefined = $state();
  let dragIndex = $state<number | null>(null);
  let overIndex = $state<number | null>(null);

  function onGripDown(e: PointerEvent, index: number) {
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragIndex = index;
    overIndex = index;
  }
  function onGripMove(e: PointerEvent) {
    if (dragIndex === null || !list) return;
    const rows = Array.from(list.querySelectorAll<HTMLElement>('[data-ui]'), (el) => el.getBoundingClientRect());
    const i = dropIndexAt(rows, e.clientY);
    if (i >= 0) overIndex = i;
  }
  function onGripUp(e: PointerEvent) {
    if (dragIndex === null) return;
    (e.currentTarget as HTMLElement).releasePointerCapture?.(e.pointerId);
    if (overIndex !== null && overIndex !== dragIndex) void player.reorderQueue(dragIndex, overIndex);
    dragIndex = null;
    overIndex = null;
  }
  function onGripKey(e: KeyboardEvent, index: number) {
    const t = player.queue[index];
    if (e.key === 'ArrowUp' && index > 0) {
      e.preventDefault();
      void player.reorderQueue(index, index - 1);
      focusGrip(index - 1);
      if (t) ui.announce(`${cleanTitle(t.title)} moved to position ${index}`);
    } else if (e.key === 'ArrowDown' && index < player.queue.length - 1) {
      e.preventDefault();
      void player.reorderQueue(index, index + 1);
      focusGrip(index + 1);
      if (t) ui.announce(`${cleanTitle(t.title)} moved to position ${index + 2}`);
    } else if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      remove(index);
    }
  }
  function focusGrip(index: number) {
    void tick().then(() => list?.querySelector<HTMLElement>(`[data-ui="${index}"] .grip`)?.focus());
  }
  function remove(index: number) {
    const t = player.queue[index];
    void player.removeFromQueue(index);
    if (t) ui.announce(`Removed ${cleanTitle(t.title)} from the queue`);
    const n = player.queue.length - 1;
    if (n > 0) focusGrip(Math.min(index, n - 1));
  }
</script>

<div class="upnext" aria-label="Up next">
  {#if upNext.length > 0}
    <p class="group summary">
      {upNext.length}
      {upNext.length === 1 ? 'song' : 'songs'} up next{#if total > 0}&nbsp;· {formatTime(total)}{/if}
    </p>
    <ol class="rows" bind:this={list}>
      {#each upNext as t, i (keys[i])}
        <li
          class="item"
          class:dragging={dragIndex === i}
          class:over-above={overIndex === i && dragIndex !== null && dragIndex > i}
          class:over-below={overIndex === i && dragIndex !== null && dragIndex < i}
          data-ui={i}
          animate:flip={flipParams}
        >
          <button
            class="grip"
            aria-label="{i + 1} of {upNext.length}: {cleanTitle(t.title)}. Arrow up or down to move, Delete to remove."
            title="Drag to reorder (or arrow keys)"
            onpointerdown={(e) => onGripDown(e, i)}
            onpointermove={onGripMove}
            onpointerup={onGripUp}
            onpointercancel={onGripUp}
            onkeydown={(e) => onGripKey(e, i)}
          >
            <Icon name="grip" size={15} />
          </button>
          <button class="row" onclick={() => player.playFromQueue(i)} title="Play {cleanTitle(t.title)}">
            <span class="art">
              <Cover url={t.cover_url} cssPx={36}><Icon name="note" size={14} /></Cover>
            </span>
            <span class="meta">
              <span class="t">{cleanTitle(t.title)}</span>
              <span class="a">{t.artists || 'Unknown artist'}</span>
            </span>
            <span class="dur">{formatTime(t.duration_secs)}</span>
          </button>
          <button
            class="remove"
            aria-label="Remove {cleanTitle(t.title)} from the queue"
            title="Remove"
            onclick={() => remove(i)}
          >
            <Icon name="close" size={13} />
          </button>
        </li>
      {/each}
    </ol>
  {:else}
    <div class="empty">
      <p class="big">Queue is empty.</p>
      <p>Songs you add from Search land here and play next.</p>
      <button class="find" onclick={() => ui.go('home')}><Icon name="search" size={15} /> Find a song</button>
    </div>
  {/if}

  {#if before.length > 0}
    <div class="before">
      <p class="group">Played before</p>
      <ol class="rows">
        {#each before as t, i (t.id + '|h' + i)}
          <li>
            <button class="row dim" onclick={() => player.play(t)} title="Play {cleanTitle(t.title)} again">
              <span class="art">
                <Cover url={t.cover_url} cssPx={36}><Icon name="note" size={14} /></Cover>
              </span>
              <span class="meta">
                <span class="t">{cleanTitle(t.title)}</span>
                <span class="a">{t.artists || 'Unknown artist'}</span>
              </span>
              <span class="dur">{formatTime(t.duration_secs)}</span>
            </button>
          </li>
        {/each}
      </ol>
    </div>
  {/if}
</div>

<style>
  .upnext {
    height: 100%;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    padding-right: var(--space-1);
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  /* upcoming row: [grip] [row (grows)] [remove] */
  .item {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 2px;
    border-radius: var(--radius-control);
  }
  .item.dragging {
    background: var(--np-surface-2);
  }
  .item.over-above {
    box-shadow: inset 0 2px 0 var(--fg);
  }
  .item.over-below {
    box-shadow: inset 0 -2px 0 var(--fg);
  }
  .grip {
    display: grid;
    place-items: center;
    width: 22px;
    height: 36px;
    color: var(--np-fg-faint);
    cursor: grab;
    touch-action: none;
    border-radius: var(--radius-thumb);
  }
  .grip:hover {
    color: var(--fg);
  }
  .grip:active {
    cursor: grabbing;
  }
  .remove {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    color: var(--np-fg-muted);
    opacity: 0.45;
    transition:
      opacity var(--dur-2),
      color var(--dur-2);
  }
  .item:hover .remove,
  .item:focus-within .remove,
  .remove:focus-visible {
    opacity: 1;
  }
  .remove:hover {
    color: var(--danger);
  }
  @media (hover: none) {
    .remove {
      opacity: 1;
    }
  }
  .row {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) auto;
    gap: var(--space-3);
    align-items: center;
    width: 100%;
    min-height: 44px;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-control);
    text-align: left;
    transition:
      background var(--dur-2) var(--ease-out),
      transform var(--dur-2) var(--ease-out);
  }
  .row:hover,
  .row:focus-visible {
    background: var(--np-surface-2);
  }
  .row:active {
    transform: scale(0.99);
  }
  .row:focus-visible,
  .grip:focus-visible,
  .remove:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: -2px;
  }
  .art {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: var(--radius-thumb);
    overflow: hidden;
    background: var(--np-surface-2);
    color: var(--np-fg-muted);
  }
  .meta {
    display: grid;
    min-width: 0;
    line-height: 1.25;
  }
  .t {
    font-size: 14px;
    font-weight: 550;
    letter-spacing: -0.01em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .a {
    font-size: var(--text-sm);
    color: var(--np-fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dur {
    font-size: var(--text-sm);
    color: var(--np-fg-muted);
    font-variant-numeric: tabular-nums;
  }
  .dim .t {
    font-weight: 500;
    color: var(--np-fg-muted);
  }
  .before {
    margin-top: var(--space-4);
    padding-top: var(--space-3);
    border-top: 1px solid var(--np-line);
  }
  .group {
    margin: 0 0 6px var(--space-2);
    font-size: var(--text-xs);
    color: var(--np-fg-muted);
  }
  .summary {
    font-variant-numeric: tabular-nums;
  }
  .empty {
    padding: var(--space-2) var(--space-2) 0;
    color: var(--np-fg-muted);
  }
  .empty p {
    margin: 0 0 6px;
    font-size: var(--text-sm);
  }
  .empty .big {
    color: var(--fg);
    font-size: 16px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .find {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-2);
    height: 40px;
    padding: 0 var(--space-4);
    border-radius: var(--radius-control);
    border: 1px solid var(--np-line-strong);
    font-size: var(--text-sm);
    font-weight: 550;
    color: var(--fg);
    transition:
      background var(--dur-2) var(--ease-out),
      transform var(--dur-2) var(--ease-spring);
  }
  .find:hover {
    background: var(--np-surface-2);
    transform: translateY(-1px);
  }
  .find:active {
    transform: scale(0.97);
  }
</style>
