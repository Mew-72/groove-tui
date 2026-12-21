<script module lang="ts">
  /** Reorder hooks for a playlist being edited. */
  export interface RowReorder {
    count: number;
    /** Move this row's song to `to`. */
    move: (to: number) => void;
    /** A row was dropped on this one: move the dragged song (by id) here. */
    dropHere: (draggedId: string) => void;
  }
</script>

<script lang="ts">
  import type { Track } from '../../lib/ipc';
  import { cleanTitle, formatTime } from '../../lib/format';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import { library } from '../../lib/stores/library.svelte';
  import AddToPlaylistPopover from './AddToPlaylistPopover.svelte';
  import LikeButton from './LikeButton.svelte';
  import MoreMenu, { type MenuEntry } from './MoreMenu.svelte';
  import PlaylistChecklist from './PlaylistChecklist.svelte';

  let {
    track,
    index,
    list,
    meta = null,
    onRemove = null,
    removeLabel = 'Remove from this playlist',
    reorder = null,
    popoverAlign = 'right',
  }: {
    track: Track;
    index: number;
    /** The full list this row belongs to, so a click plays from here onward. */
    list: Track[];
    /** Override the right-hand meta (e.g. a time-ago). Defaults to the duration. */
    meta?: string | null;
    /** When given, a remove action is offered (playlist context). */
    onRemove?: (() => void) | null;
    removeLabel?: string;
    /** When given, the row shows move up/down and can be dragged (playlist edit mode). */
    reorder?: RowReorder | null;
    popoverAlign?: 'left' | 'right';
  } = $props();

  const DRAG_TYPE = 'application/x-groove-track';
  let dropTarget = $state(false);

  const menuItems = $derived.by<MenuEntry[]>(() => {
    const liked = library.isLiked(track.id);
    const items: MenuEntry[] = [
      { label: current && live ? 'Pause' : 'Play now', icon: current && live ? 'pause' : 'play', onSelect: play },
      { label: 'Play next', icon: 'playNext', onSelect: playNext },
      { label: queued ? 'Add to queue again' : 'Add to queue', icon: 'queue', onSelect: add },
      {
        label: liked ? 'Remove from Liked' : 'Add to Liked',
        icon: liked ? 'heartFilled' : 'heart',
        checked: liked,
        onSelect: () => void library.toggleLike(track),
      },
    ];
    if (reorder) {
      items.push(
        { label: 'Move up', icon: 'chevronUp', onSelect: () => reorder.move(index - 1), disabled: index === 0, divider: true },
        { label: 'Move down', icon: 'chevronDown', onSelect: () => reorder.move(index + 1), disabled: index >= reorder.count - 1 },
      );
    }
    if (onRemove) items.push({ label: removeLabel, icon: 'trash', onSelect: onRemove, danger: true, divider: !reorder });
    items.push({ label: 'View source', icon: 'arrowUpRight', onSelect: () => void library.openSource(track), divider: true });
    return items;
  });

  const display = $derived(cleanTitle(track.title));
  const current = $derived(player.track?.id === track.id);
  const live = $derived(current && player.status === 'playing');
  const queued = $derived(player.queue.some((t) => t.id === track.id));
  const rightMeta = $derived(meta ?? formatTime(track.duration_secs));

  let justAdded = $state(false);
  let addedTimer: ReturnType<typeof setTimeout> | undefined;
  let justNext = $state(false);
  let nextTimer: ReturnType<typeof setTimeout> | undefined;

  function play() {
    if (current && (player.status === 'playing' || player.status === 'paused')) {
      void player.togglePlay();
      return;
    }
    void player.playAll(list, index);
    ui.announce(`Playing ${display}`);
  }

  function add() {
    void player.enqueue(track);
    ui.flash('Added to queue');
    ui.announce(`Added ${display} to the queue`);
    justAdded = true;
    clearTimeout(addedTimer);
    addedTimer = setTimeout(() => (justAdded = false), 1400);
  }

  function playNext() {
    void player.playNext(track);
    ui.flash('Playing next');
    ui.announce(`${display} will play next`);
    justNext = true;
    clearTimeout(nextTimer);
    nextTimer = setTimeout(() => (justNext = false), 1400);
  }
</script>

<li
  class="row"
  class:current
  class:editing={!!reorder}
  class:drop={dropTarget}
  style:--i={index}
  draggable={reorder ? 'true' : undefined}
  ondragstart={(e) => {
    if (!reorder || !e.dataTransfer) return;
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData(DRAG_TYPE, track.id);
  }}
  ondragover={(e) => {
    if (!reorder || !e.dataTransfer?.types.includes(DRAG_TYPE)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'move';
    dropTarget = true;
  }}
  ondragleave={() => (dropTarget = false)}
  ondrop={(e) => {
    dropTarget = false;
    const dragged = e.dataTransfer?.getData(DRAG_TYPE);
    if (!reorder || !dragged) return;
    e.preventDefault();
    if (dragged !== track.id) reorder.dropHere(dragged);
  }}
>
  {#if reorder}
    <span class="grip" aria-hidden="true" title="Drag to reorder"><Icon name="grip" size={16} /></span>
  {/if}
  <button
    class="main"
    onclick={play}
    aria-label="{current && live ? 'Pause' : 'Play'} {display}{track.artists ? ` by ${track.artists}` : ''}"
    title={track.title}
  >
    <span class="no" aria-hidden="true">{String(index + 1).padStart(2, '0')}</span>
    <span class="thumb">
      <Cover url={track.cover_url} cssPx={48} eager={index < 8} priority={index < 6}>
        <span class="thumb-fallback"><Icon name="note" size={16} /></span>
      </Cover>
      <span class="thumb-overlay">
        {#if live}
          <span class="eq" aria-hidden="true"><i></i><i></i><i></i></span>
        {:else}
          <Icon name="play" size={16} />
        {/if}
      </span>
    </span>
    <span class="text">
      <span class="title">{display}</span>
      {#if track.artists}<span class="sub">{track.artists}</span>{/if}
    </span>
  </button>

  <span class="meta">{rightMeta}</span>

  <div class="actions">
    {#if reorder}
      <button class="act" aria-label="Move {display} up" title="Move up" disabled={index === 0} onclick={() => reorder.move(index - 1)}>
        <Icon name="chevronUp" size={16} />
      </button>
      <button
        class="act"
        aria-label="Move {display} down"
        title="Move down"
        disabled={index >= reorder.count - 1}
        onclick={() => reorder.move(index + 1)}
      >
        <Icon name="chevronDown" size={16} />
      </button>
      {#if onRemove}
        <button class="act remove" aria-label="{removeLabel}: {display}" title={removeLabel} onclick={onRemove}>
          <Icon name="trash" size={15} />
        </button>
      {/if}
    {:else}
      <LikeButton {track} size={16} variant="ring" />
      <button class="act next" class:done={justNext} aria-label="Play {display} next" title="Play next" onclick={playNext}>
        <span class="act-icon lightning"><Icon name="playNext" size={15} /></span>
        <span class="act-icon check"><Icon name="check" size={15} /></span>
      </button>
      <button
        class="act add"
        class:done={justAdded || queued}
        aria-label={queued ? `${display} is in the queue` : `Add ${display} to the queue`}
        title={queued ? 'In queue' : 'Add to queue'}
        onclick={add}
      >
        <span class="act-icon plus"><Icon name="queue" size={16} /></span>
        <span class="act-icon check"><Icon name="check" size={16} /></span>
      </button>
      <AddToPlaylistPopover {track} align={popoverAlign} size="sm" labelled />
    {/if}
    <MoreMenu label="More actions for {display}" items={menuItems}>
      {#snippet extra(close)}<PlaylistChecklist {track} onDone={close} />{/snippet}
    </MoreMenu>
  </div>
</li>

<style>
  /* Poster row: hairline-separated, a number column, a square 48px cover, tabular meta. */
  .row {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 8px;
    border-bottom: 1px solid var(--line);
    animation: row-in var(--dur-3) var(--ease-out) both;
    animation-delay: calc(min(var(--i), 12) * 28ms);
  }
  .row::before {
    content: '';
    position: absolute;
    inset: 0;
    background: var(--surface-hover);
    opacity: 0;
    transition: opacity var(--dur-2) var(--ease-out);
    pointer-events: none;
  }
  /* The song playing now: an accent bar on the left edge. */
  .row::after {
    content: '';
    position: absolute;
    left: 0;
    top: 8px;
    bottom: 8px;
    width: 2px;
    background: var(--art-accent);
    opacity: 0;
    pointer-events: none;
  }
  .row.current::after {
    opacity: 1;
  }
  .row:hover::before,
  .row:focus-within::before,
  .row.current::before {
    opacity: 1;
  }
  .main {
    position: relative;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 8px 6px 8px 8px;
    border-radius: 0;
    text-align: left;
  }
  .main:focus-visible {
    border-radius: 0;
  }
  .no {
    flex: none;
    width: 2.6ch;
    font-size: var(--text-2xs);
    font-weight: 500;
    letter-spacing: 0.08em;
    font-variant-numeric: tabular-nums;
    color: var(--fg-muted);
    text-align: right;
  }
  .current .no {
    color: var(--art-accent);
  }
  :global([data-theme='dark']) .current .no {
    color: color-mix(in oklab, var(--art-accent) 60%, var(--fg));
  }
  .thumb {
    position: relative;
    flex: none;
    width: 48px;
    height: 48px;
    border-radius: 0;
    overflow: hidden;
    background: var(--surface-hover);
    outline: 1px solid var(--line);
    outline-offset: -1px;
  }
  .thumb :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: transform var(--dur-3) var(--ease-out);
  }
  .row:hover .thumb :global(img) {
    transform: scale(1.05);
  }
  .thumb-fallback {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    color: var(--fg-muted);
  }
  .thumb-overlay {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.45);
    color: #fff;
    opacity: 0;
    transition: opacity var(--dur-2) var(--ease-out);
  }
  .row:hover .thumb-overlay,
  .main:focus-visible .thumb-overlay,
  .current .thumb-overlay {
    opacity: 1;
  }
  .text {
    display: grid;
    min-width: 0;
    transition: transform var(--dur-3) var(--ease-out);
  }
  .row:hover .text {
    transform: translateX(3px);
  }
  .title {
    font-size: 15px;
    font-weight: 550;
    letter-spacing: -0.01em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    font-size: 12.5px;
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    position: relative;
    color: var(--fg-muted);
    font-size: var(--text-xs);
    letter-spacing: 0.04em;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    padding-right: 2px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-right: 6px;
  }
  /* Keep the action cluster compact; reveal on hover/focus like ResultRow. */
  .actions :global(.like.ring),
  .act {
    opacity: 0;
    transform: scale(0.8);
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-3) var(--ease-spring),
      border-color var(--dur-2);
  }
  .actions :global(.like.on),
  .row:hover .actions :global(.like.ring),
  .row:focus-within .actions :global(.like.ring),
  .row:hover .act,
  .row:focus-within .act,
  .act.done {
    opacity: 1;
    transform: none;
  }
  .act {
    position: relative;
    flex: none;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
    color: var(--fg);
  }
  .act:hover:not(.done) {
    border-color: var(--fg);
  }
  .act:active {
    transform: scale(0.9);
  }
  .act:focus-visible {
    border-radius: 50%;
  }
  .act.remove:hover {
    border-color: var(--danger);
    color: var(--danger);
  }
  .act:disabled {
    opacity: 0.3 !important;
  }
  /* The labelled Add-to-playlist pill reveals with the other row actions. */
  .actions :global(.atp .trigger) {
    opacity: 0;
    transition:
      opacity var(--dur-2) var(--ease-out),
      border-color var(--dur-2);
  }
  .row:hover .actions :global(.atp .trigger),
  .row:focus-within .actions :global(.atp .trigger) {
    opacity: 1;
  }
  /* The three-dot menu stays faintly visible so row actions are discoverable without hover. */
  .actions :global(.more) {
    opacity: 0.45;
  }
  .row:hover .actions :global(.more),
  .row:focus-within .actions :global(.more),
  .actions :global(.more.open) {
    opacity: 1;
  }
  /* Edit mode: grip + always-visible reorder controls; the row is a drop target. */
  .row.editing {
    grid-template-columns: auto minmax(0, 1fr) auto auto;
  }
  .row.editing .act {
    opacity: 1;
    transform: none;
  }
  .grip {
    position: relative;
    display: grid;
    place-items: center;
    width: 22px;
    margin-left: 4px;
    color: var(--fg-muted);
    cursor: grab;
  }
  /* Drop target: the left accent bar becomes a full-width ink line on the top edge. */
  .row.drop::after {
    left: 0;
    right: 0;
    top: -1px;
    bottom: auto;
    width: auto;
    height: 2px;
    background: var(--fg);
    opacity: 1;
  }
  .act-icon {
    grid-area: 1 / 1;
    transition:
      transform var(--dur-3) var(--ease-spring),
      opacity var(--dur-2);
  }
  .check {
    opacity: 0;
    transform: scale(0.4) rotate(-45deg);
  }
  .done .plus,
  .done .lightning {
    opacity: 0;
    transform: scale(0.4) rotate(90deg);
  }
  .done .check {
    opacity: 1;
    transform: none;
  }
  .eq {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 14px;
  }
  .eq i {
    width: 3px;
    height: 100%;
    background: currentColor;
    border-radius: 1px;
    transform-origin: 50% 100%;
    animation: eq 0.9s ease-in-out infinite;
  }
  .eq i:nth-child(2) {
    animation-delay: -0.3s;
  }
  .eq i:nth-child(3) {
    animation-delay: -0.6s;
  }
  @keyframes eq {
    0%,
    100% {
      transform: scaleY(0.3);
    }
    50% {
      transform: scaleY(1);
    }
  }
  @keyframes row-in {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
  .grip:hover {
    color: var(--fg);
  }
  /* Narrow rows: hide the duration/meta to keep the actions reachable. */
  @container (max-width: 460px) {
    .meta {
      display: none;
    }
    .main {
      gap: 10px;
    }
  }
  /* Very narrow: Play next / Queue / Playlist live in the three-dot menu only. */
  @container (max-width: 420px) {
    .no {
      display: none;
    }
    .actions .act.next,
    .actions .act.add,
    .actions :global(.atp) {
      display: none;
    }
  }
</style>
