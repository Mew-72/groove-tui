<script lang="ts">
  import type { Track } from '../../lib/ipc';
  import { cleanTitle } from '../../lib/format';
  import { library } from '../../lib/stores/library.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';

  let {
    track,
    align = 'right',
    size = 'md',
    labelled = false,
  }: {
    track: Track;
    align?: 'left' | 'right';
    size?: 'sm' | 'md';
    /** Show a visible "Playlist" label next to the icon (rows). */
    labelled?: boolean;
  } = $props();

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let trigger: HTMLButtonElement | undefined = $state();
  let nameInput: HTMLInputElement | undefined = $state();
  let newName = $state('');
  let creating = $state(false);
  const panelId = $props.id();

  const inPlaylist = (id: string) => library.playlist(id)?.tracks.some((t) => t.id === track.id) ?? false;

  $effect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) close();
    };
    document.addEventListener('pointerdown', onDown);
    return () => document.removeEventListener('pointerdown', onDown);
  });

  function close() {
    open = false;
    newName = '';
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape' && open) {
      close();
      trigger?.focus();
      e.stopPropagation();
    }
  }

  function toggle(id: string) {
    const name = library.playlist(id)?.name ?? 'playlist';
    if (inPlaylist(id)) {
      void library.removeFromPlaylist(id, track.id);
      ui.announce(`Removed from ${name}`);
    } else {
      void library.addToPlaylist(id, track);
      ui.announce(`Added to ${name}`);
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
      newName = '';
      close();
    }
  }
</script>

<div class="atp {align}" class:sm={size === 'sm'} class:labelled bind:this={root} onkeydown={onKeyDown} role="presentation">
  <button
    class="trigger"
    bind:this={trigger}
    aria-label="Add {cleanTitle(track.title)} to a playlist"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-controls={panelId}
    title="Add to playlist"
    onclick={() => {
      open = !open;
      if (open) newName = '';
    }}
  >
    <Icon name="playlistAdd" size={size === 'sm' ? 15 : 16} />
    {#if labelled}<span class="trigger-label">Playlist</span>{/if}
  </button>

  <div class="panel poster-menu" class:open id={panelId} inert={!open} role="menu" aria-label="Add to playlist">
    <p class="poster-menu-label">Add to playlist</p>
    {#if library.playlists.length > 0}
      <ul class="list">
        {#each library.playlists as p (p.id)}
          {@const checked = inPlaylist(p.id)}
          <li>
            <button class="poster-menu-item opt" role="menuitemcheckbox" aria-checked={checked} onclick={() => toggle(p.id)}>
              <span class="box" class:on={checked}>{#if checked}<Icon name="check" size={13} />{/if}</span>
              <span class="opt-name">{p.name}</span>
              <span class="opt-count">{p.tracks.length}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="empty">No playlists yet. Make one below.</p>
    {/if}

    <form
      class="new"
      onsubmit={(e) => {
        e.preventDefault();
        void createAndAdd();
      }}
    >
      <input
        bind:this={nameInput}
        bind:value={newName}
        class="new-input"
        type="text"
        maxlength="80"
        placeholder="New playlist…"
        aria-label="New playlist name"
      />
      <button class="new-go" type="submit" disabled={!newName.trim() || creating} aria-label="Create playlist and add this song">
        <Icon name="plus" size={15} />
      </button>
    </form>
  </div>
</div>

<style>
  .atp {
    position: relative;
    width: max-content;
  }
  .trigger {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
    color: var(--fg);
    transition:
      transform var(--dur-2) var(--ease-spring),
      border-color var(--dur-2);
  }
  .sm .trigger {
    width: 30px;
    height: 30px;
  }
  /* Labelled pill: icon + "Playlist", so the action reads without hovering. */
  .labelled .trigger {
    display: inline-flex;
    gap: 6px;
    width: auto;
    padding: 0 12px 0 10px;
    border-radius: var(--radius-pill);
  }
  .labelled.sm .trigger {
    height: 34px;
  }
  .labelled .trigger:focus-visible {
    border-radius: var(--radius-pill);
  }
  .trigger-label {
    font-size: var(--text-2xs);
    font-weight: 600;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    white-space: nowrap;
  }
  @container (max-width: 560px) {
    .labelled .trigger {
      width: 34px;
      padding: 0;
      justify-content: center;
      border-radius: 50%;
    }
    .trigger-label {
      display: none;
    }
  }
  .trigger:hover {
    border-color: var(--fg);
    transform: scale(1.06);
  }
  .trigger:active {
    transform: scale(0.92);
  }
  .trigger:focus-visible {
    border-radius: 50%;
  }
  /* Surface, items and label come from .poster-menu in styles/hero.css; placement stays here. */
  .panel {
    --pop-min-w: 0px;
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 40;
    width: min(260px, calc(100vw - 32px));
    max-height: min(360px, 60vh);
    overflow-y: auto;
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
  .list {
    list-style: none;
    margin: 0 0 6px;
    padding: 0;
    display: grid;
  }
  .list li + li {
    border-top: var(--poster-hair) solid var(--pop-line);
  }
  .opt {
    display: grid;
    grid-template-columns: auto 1fr auto;
  }
  .box {
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border: 1px solid var(--pop-line-strong);
    color: var(--pop-bg);
  }
  .box.on {
    background: var(--pop-fg);
    border-color: var(--pop-fg);
  }
  .opt-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .opt-count {
    color: var(--pop-muted);
    font-size: var(--text-2xs);
    letter-spacing: 0.08em;
    font-variant-numeric: tabular-nums;
  }
  .empty {
    margin: 4px 8px 8px;
    font-size: var(--text-xs);
    color: var(--pop-muted);
  }
  .new {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 6px;
    padding: 8px 4px 2px;
    border-top: var(--poster-hair) solid var(--pop-line-strong);
  }
  .new-input {
    height: 34px;
    padding: 0 2px;
    border: 0;
    border-bottom: 1px solid var(--pop-line-strong);
    border-radius: 0;
    background: transparent;
    color: var(--pop-fg);
    font-size: var(--text-sm);
    min-width: 0;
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
    width: 34px;
    height: 34px;
    border-radius: 0;
    background: var(--pop-fg);
    color: var(--pop-bg);
    transition:
      transform var(--dur-2) var(--ease-spring),
      opacity var(--dur-2);
  }
  .new-go:hover:not(:disabled) {
    transform: scale(1.06);
  }
  .new-go:active:not(:disabled) {
    transform: scale(0.9);
  }
  .new-go:disabled {
    opacity: 0.35;
  }
  .new-go:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: 1px;
  }
</style>
