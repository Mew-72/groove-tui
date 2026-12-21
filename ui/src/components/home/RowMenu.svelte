<script lang="ts">
  /**
   * Three-dot menu for a search result: every row action in one keyboard-friendly list
   * (Play now, Play next, Add to queue, Like) plus the rarer Add to playlist. It is a top-layer
   * popover, so the scrolling results list never clips it; the browser gives it Esc and
   * click-outside dismissal and returns focus to the trigger. Arrow keys / Home / End move
   * between items.
   */
  import type { Track } from '../../lib/ipc';
  import { menuPosition, nextMenuIndex } from '../../lib/menu-position';
  import { library } from '../../lib/stores/library.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';

  let {
    track,
    display,
    onPlayNow,
    onPlayNext,
    onAddToQueue,
  }: {
    track: Track;
    display: string;
    onPlayNow: () => void;
    onPlayNext: () => void;
    onAddToQueue: () => void;
  } = $props();

  const menuId = $props.id();
  let trigger: HTMLButtonElement | undefined = $state();
  let panel: HTMLDivElement | undefined = $state();
  let open = $state(false);
  let newName = $state('');
  let creating = $state(false);

  const liked = $derived(library.isLiked(track.id));
  const inPlaylist = (id: string) => library.playlist(id)?.tracks.some((t) => t.id === track.id) ?? false;

  function place() {
    if (!trigger || !panel) return;
    const r = trigger.getBoundingClientRect();
    const size = { width: panel.offsetWidth || 260, height: panel.offsetHeight || 320 };
    const pos = menuPosition(r, size, { width: window.innerWidth, height: window.innerHeight });
    panel.style.top = `${pos.top}px`;
    panel.style.left = `${pos.left}px`;
  }

  function onBeforeToggle(e: ToggleEvent) {
    if (e.newState === 'open') place();
  }

  function onToggle(e: ToggleEvent) {
    open = e.newState === 'open';
    if (!open) {
      newName = '';
      return;
    }
    place(); // real size now that it is laid out
    panel?.querySelector<HTMLElement>('[role^="menuitem"]')?.focus();
  }

  // A fixed menu would drift from its row when the list scrolls or the window resizes: close it.
  $effect(() => {
    if (!open) return;
    const hide = (e: Event) => {
      if (panel && e.target instanceof Node && panel.contains(e.target)) return;
      panel?.hidePopover();
    };
    window.addEventListener('scroll', hide, true);
    window.addEventListener('resize', hide);
    return () => {
      window.removeEventListener('scroll', hide, true);
      window.removeEventListener('resize', hide);
    };
  });

  function close() {
    panel?.hidePopover();
  }

  function run(action: () => void) {
    close();
    action();
  }

  function toggleLike() {
    const was = liked;
    void library.toggleLike(track);
    ui.announce(was ? `Removed ${display} from Liked` : `Added ${display} to Liked`);
  }

  function togglePlaylist(id: string) {
    const name = library.playlist(id)?.name ?? 'playlist';
    if (inPlaylist(id)) {
      void library.removeFromPlaylist(id, track.id);
      ui.announce(`Removed from ${name}`);
    } else {
      void library.addToPlaylist(id, track);
      ui.announce(`Added to ${name}`);
      ui.flash(`Added to ${name}`);
    }
  }

  async function createAndAdd() {
    const name = newName.trim();
    if (!name || creating) return;
    creating = true;
    const id = await library.createPlaylist(name, [track]);
    creating = false;
    if (id) {
      ui.announce(`Created ${name} with this song`);
      ui.flash(`Added to ${name}`);
      close();
    }
  }

  function onKeyDown(e: KeyboardEvent) {
    if (!panel) return;
    // Keep the app's global shortcuts (volume on arrows, page keys) out of the menu.
    e.stopPropagation();
    if (e.target instanceof HTMLInputElement) return;
    const items = [...panel.querySelectorAll<HTMLElement>('[role^="menuitem"]:not(:disabled)')];
    const current = items.indexOf(document.activeElement as HTMLElement);
    const next = nextMenuIndex(current, items.length, e.key);
    if (next === null) return;
    e.preventDefault();
    items[next]?.focus();
  }
</script>

<button
  class="more"
  class:open
  bind:this={trigger}
  popovertarget={menuId}
  aria-label="More actions for {display}"
  aria-haspopup="menu"
  aria-expanded={open}
  title="More actions"
>
  <Icon name="more" size={18} stroke={2.6} />
</button>

<div
  class="menu poster-menu"
  id={menuId}
  popover="auto"
  role="menu"
  tabindex="-1"
  aria-label="Actions for {display}"
  bind:this={panel}
  onbeforetoggle={onBeforeToggle}
  ontoggle={onToggle}
  onkeydown={onKeyDown}
>
  <button class="poster-menu-item" role="menuitem" onclick={() => run(onPlayNow)}>
    <span class="ico"><Icon name="play" size={16} /></span> <span>Play now</span>
  </button>
  <button class="poster-menu-item" role="menuitem" onclick={() => run(onPlayNext)}>
    <span class="ico"><Icon name="playNext" size={16} /></span> <span>Play next</span>
  </button>
  <button class="poster-menu-item" role="menuitem" onclick={() => run(onAddToQueue)}>
    <span class="ico"><Icon name="queue" size={16} /></span> <span>Add to queue</span>
  </button>
  <button class="poster-menu-item" role="menuitemcheckbox" aria-checked={liked} onclick={() => run(toggleLike)}>
    <span class="ico" class:liked><Icon name={liked ? 'heartFilled' : 'heart'} size={16} /></span>
    <span>{liked ? 'Remove from Liked' : 'Add to Liked'}</span>
  </button>

  <div class="poster-menu-rule" role="separator"></div>
  <p class="poster-menu-label" id="{menuId}-pl">Add to playlist</p>
  <div role="group" aria-labelledby="{menuId}-pl">
    {#each library.playlists as p (p.id)}
      {@const checked = inPlaylist(p.id)}
      <button class="poster-menu-item" role="menuitemcheckbox" aria-checked={checked} onclick={() => togglePlaylist(p.id)}>
        <span class="box" class:on={checked}>{#if checked}<Icon name="check" size={12} />{/if}</span>
        <span class="name">{p.name}</span>
        <span class="count">{p.tracks.length}</span>
      </button>
    {:else}
      <p class="empty">No playlists yet. Name one below.</p>
    {/each}
  </div>
  <form
    class="new"
    onsubmit={(e) => {
      e.preventDefault();
      void createAndAdd();
    }}
  >
    <input
      bind:value={newName}
      class="new-input"
      type="text"
      maxlength="80"
      placeholder="New playlist…"
      aria-label="New playlist name"
    />
    <button class="new-go" type="submit" disabled={!newName.trim() || creating} aria-label="Create playlist and add this song" title="Create and add">
      <Icon name="plus" size={15} />
    </button>
  </form>
</div>

<style>
  .more {
    position: relative;
    flex: none;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    color: var(--fg);
    /* Always faintly visible, so the row's actions are discoverable without hovering. */
    opacity: 0.45;
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-2) var(--ease-spring),
      background var(--dur-2);
  }
  .more:hover,
  .more.open {
    opacity: 1;
    background: var(--surface-hover);
  }
  :global(.row:hover) .more,
  :global(.row:focus-within) .more {
    opacity: 1;
  }
  .more:active {
    transform: scale(0.9);
  }
  .more:focus-visible {
    opacity: 1;
    border-radius: 50%;
  }
  /* Surface, items, label and rules come from .poster-menu in styles/hero.css. */
  .menu {
    --pop-min-w: 260px;
    position: fixed;
    inset: auto;
    margin: 0;
    width: 260px;
    max-height: min(420px, calc(100vh - 16px));
    overflow-y: auto;
  }
  .menu:popover-open {
    animation: menu-in var(--dur-2) var(--ease-out) both;
  }
  .ico {
    display: grid;
    place-items: center;
    flex: none;
    color: var(--pop-muted);
  }
  .ico.liked {
    color: var(--led);
  }
  .box {
    display: grid;
    place-items: center;
    flex: none;
    width: 16px;
    height: 16px;
    border: 1px solid var(--pop-line-strong);
    color: var(--pop-bg);
  }
  .box.on {
    background: var(--pop-fg);
    border-color: var(--pop-fg);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    color: var(--pop-muted);
    font-size: var(--text-2xs);
    letter-spacing: 0.08em;
    font-variant-numeric: tabular-nums;
  }
  .empty {
    margin: 4px 10px 8px;
    font-size: var(--text-xs);
    color: var(--pop-muted);
  }
  .new {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 6px;
    padding: 6px 4px 2px;
  }
  .new-input {
    height: 32px;
    min-width: 0;
    padding: 0 2px;
    border: 0;
    border-bottom: 1px solid var(--pop-line-strong);
    border-radius: 0;
    background: transparent;
    color: var(--pop-fg);
    font-size: var(--text-sm);
  }
  .new-input::placeholder {
    color: var(--pop-muted);
  }
  .new-input:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: 1px;
    border-bottom-color: var(--pop-fg);
  }
  .new-go {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 0;
    background: var(--pop-fg);
    color: var(--pop-bg);
  }
  .new-go:disabled {
    opacity: 0.35;
  }
  @keyframes menu-in {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.98);
    }
  }
  :global([data-motion='reduced']) .menu:popover-open {
    animation: none;
  }
</style>
