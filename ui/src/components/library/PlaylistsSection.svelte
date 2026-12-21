<script lang="ts">
  import { library } from '../../lib/stores/library.svelte';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';
  import LabelChips from './LabelChips.svelte';
  import LibraryRow from './LibraryRow.svelte';
  import PlaylistCover from './PlaylistCover.svelte';
  import PlaylistFolder from './PlaylistFolder.svelte';
  import {
    PLAYLIST_SORTS,
    PLAYLIST_SORT_LABELS,
    isQueuePlaylist,
    loadChoice,
    saveChoice,
    sortPlaylists,
    type PlaylistSort,
  } from '../../lib/library-view';

  const open = $derived(library.openPlaylist);
  const openIsQueue = $derived(open ? isQueuePlaylist(open) : false);

  const SORT_KEY = 'groove.playlistSort';
  let sort = $state<PlaylistSort>(loadChoice(SORT_KEY, PLAYLIST_SORTS, 'updated'));
  function setSort(s: PlaylistSort) {
    sort = s;
    saveChoice(SORT_KEY, s);
  }
  const sorted = $derived(sortPlaylists(library.playlists, sort));

  // Rename / Edit songs from a card's menu: act once when the detail view opens.
  let editing = $state(false);
  $effect(() => {
    const id = library.openPlaylistId;
    if (!id) return;
    editing = false;
    const intent = library.takeOpenIntent();
    if (intent === 'rename') queueMicrotask(startRename);
    else if (intent === 'edit') editing = true;
  });

  function findSongs() {
    ui.go('home');
    ui.announce('Search for songs to add');
  }

  function moveTo(trackId: string, to: number) {
    if (!open) return;
    void library.moveInPlaylist(open.id, trackId, to);
  }

  // ---- grid: new playlist ghost tile + save queue ------------------------------------
  let creating = $state(false);
  let newName = $state('');
  let createInput: HTMLInputElement | undefined = $state();

  async function create() {
    const name = newName.trim();
    if (!name) return;
    const id = await library.createPlaylist(name);
    if (id) {
      ui.announce(`Created ${name}`);
      newName = '';
      creating = false;
    }
  }

  async function saveQueue() {
    const tracks = player.track ? [player.track, ...player.queue] : [...player.queue];
    if (tracks.length === 0) return;
    const name = `Queue · ${new Date().toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}`;
    const id = await library.createPlaylist(name, tracks, 'queue');
    if (id) {
      ui.flash('Queue saved');
      ui.announce(`Saved the queue as ${name}. Rename it from its menu.`);
    }
  }

  function startCreate() {
    creating = true;
    newName = '';
    queueMicrotask(() => createInput?.focus());
  }

  // ---- detail view -------------------------------------------------------------------
  let renaming = $state(false);
  let renameValue = $state('');
  let renameInput: HTMLInputElement | undefined = $state();
  let confirmingDelete = $state(false);

  function back() {
    library.openPlaylistDetail(null);
    renaming = false;
    confirmingDelete = false;
    editing = false;
  }

  function startRename() {
    if (!open) return;
    renameValue = open.name;
    renaming = true;
    queueMicrotask(() => {
      renameInput?.focus();
      renameInput?.select();
    });
  }

  async function commitRename() {
    if (!open) return;
    const name = renameValue.trim();
    if (name && name !== open.name) {
      await library.renamePlaylist(open.id, name);
      ui.announce(`Renamed to ${name}`);
    }
    renaming = false;
  }

  async function doDelete() {
    if (!open) return;
    const name = open.name;
    await library.deletePlaylist(open.id);
    ui.announce(`Deleted ${name}`);
    confirmingDelete = false;
  }

  function playDetail(shuffled = false) {
    if (!open || open.tracks.length === 0) return;
    void player.playAll(open.tracks, 0, shuffled);
    ui.announce(shuffled ? `Shuffling ${open.name}` : `Playing ${open.name}`);
  }

  function addNowPlaying() {
    if (!open || !player.track) return;
    void library.addToPlaylist(open.id, player.track);
    ui.announce(`Added the current song to ${open.name}`);
  }
</script>

{#if open}
  <div class="detail">
    <div class="detail-head">
      <button class="lbtn back" onclick={back} aria-label="Back to playlists">
        <Icon name="arrowLeft" size={15} /> Playlists
      </button>
      <span class="poster-label kick" class:queue={openIsQueue}>
        {openIsQueue ? 'Saved queue' : 'Playlist'} · {open.tracks.length} {open.tracks.length === 1 ? 'song' : 'songs'}
      </span>
    </div>
    <span class="poster-rule" aria-hidden="true"></span>

    <div class="title-row">
    <span class="detail-cover" class:queue={openIsQueue}><PlaylistCover tracks={open.tracks} cssPx={112} queue={openIsQueue} /></span>
    <div class="title-col">
    {#if renaming}
      <form
        class="rename"
        onsubmit={(e) => {
          e.preventDefault();
          void commitRename();
        }}
      >
        <input
          bind:this={renameInput}
          bind:value={renameValue}
          maxlength="80"
          aria-label="Playlist name"
          onblur={() => void commitRename()}
          onkeydown={(e) => {
            if (e.key === 'Escape') {
              renaming = false;
              e.stopPropagation();
            }
          }}
        />
        <button type="submit" class="lbtn solid">Save</button>
      </form>
    {:else}
      <h2 class="title" ondblclick={startRename}>{open.name}<span class="dot">.</span></h2>
    {/if}
    </div>
    </div>

    <div class="detail-actions">
      <button class="lbtn solid" onclick={() => playDetail(false)} disabled={open.tracks.length === 0}>
        <Icon name="play" size={14} /> Play
      </button>
      <button class="lbtn" onclick={() => playDetail(true)} disabled={open.tracks.length < 2}>
        <Icon name="shuffle" size={14} /> Shuffle
      </button>
      {#if player.track}
        <button class="lbtn" onclick={addNowPlaying}>
          <Icon name="plus" size={14} /> Add now playing
        </button>
      {/if}
      <button class="lbtn" onclick={startRename}>
        <Icon name="edit" size={14} /> Rename
      </button>
      {#if open.tracks.length > 1}
        <button class="lbtn" class:on={editing} aria-pressed={editing} onclick={() => (editing = !editing)}>
          <Icon name={editing ? 'check' : 'grip'} size={14} />
          {editing ? 'Done' : 'Reorder'}
        </button>
      {/if}
      <button class="lbtn" onclick={() => void library.sharePlaylist(open.id)} disabled={open.tracks.length === 0}>
        <Icon name="share" size={14} /> Share
      </button>
      {#if confirmingDelete}
        <span class="confirm">
          <button class="lbtn danger" onclick={doDelete}>Delete for good</button>
          <button class="lbtn" onclick={() => (confirmingDelete = false)}>Keep</button>
        </span>
      {:else}
        <button class="lbtn ghost-danger" onclick={() => (confirmingDelete = true)} aria-label="Delete playlist">
          <Icon name="trash" size={14} /> Delete
        </button>
      {/if}
    </div>

    {#if open.tracks.length > 0}
      {#if editing}
        <p class="edit-hint">Drag songs by the handle, or use the arrows. Changes save as you go.</p>
      {/if}
      <ul class="list">
        {#each open.tracks as track, i (track.id)}
          <LibraryRow
            {track}
            index={i}
            list={open.tracks}
            popoverAlign="right"
            reorder={editing
              ? {
                  count: open.tracks.length,
                  move: (to) => moveTo(track.id, to),
                  dropHere: (draggedId) => moveTo(draggedId, i),
                }
              : null}
            onRemove={() => {
              void library.removeFromPlaylist(open.id, track.id);
              ui.announce(`Removed ${track.title} from ${open.name}`);
            }}
          />
        {/each}
      </ul>
    {:else}
      <div class="detail-empty">
        <span class="empty-icon"><Icon name="note" size={22} /></span>
        <div>
          <h3>Nothing in here yet</h3>
          <p>Search for songs, then use <strong>Playlist</strong> on any row to drop them in.</p>
        </div>
        <button class="lbtn solid" onclick={findSongs}>
          <Icon name="search" size={14} /> Search songs
        </button>
        {#if player.track}
          <button class="lbtn" onclick={addNowPlaying}>
            <Icon name="plus" size={14} /> Add now playing
          </button>
        {/if}
      </div>
    {/if}
  </div>
{:else}
  {#if library.playlists.length === 0}
    <div class="grid-empty">
      <p>No playlists yet. Make one below, or find songs first and add them with <strong>Playlist</strong>.</p>
      <button class="lbtn" onclick={findSongs}><Icon name="search" size={14} /> Search songs</button>
    </div>
  {/if}
  {#if library.playlists.length > 1}
    <div class="sort">
      <LabelChips caption="Sort" label="Sort playlists" options={PLAYLIST_SORTS} labels={PLAYLIST_SORT_LABELS} value={sort} onselect={setSort} />
    </div>
  {/if}
  <div class="grid">
    {#each sorted as p (p.id)}
      <PlaylistFolder playlist={p} onOpen={(id, intent) => library.openPlaylistDetail(id, intent)} />
    {/each}

    <!-- New playlist ghost folder -->
    <div class="ghost-tile">
      {#if creating}
        <form
          class="ghost-form"
          onsubmit={(e) => {
            e.preventDefault();
            void create();
          }}
        >
          <input
            bind:this={createInput}
            bind:value={newName}
            maxlength="80"
            placeholder="Playlist name…"
            aria-label="New playlist name"
            onblur={() => {
              if (!newName.trim()) creating = false;
            }}
            onkeydown={(e) => {
              if (e.key === 'Escape') {
                creating = false;
                e.stopPropagation();
              }
            }}
          />
          <button type="submit" class="lbtn solid" disabled={!newName.trim()}>Create</button>
        </form>
      {:else}
        <button class="ghost-btn" onclick={startCreate} aria-label="New playlist">
          <span class="plus"><Icon name="plus" size={26} /></span>
          <span class="poster-label">New playlist</span>
        </button>
      {/if}
      {#if player.queue.length > 0 || player.track}
        <button class="lbtn save-queue" onclick={saveQueue} title="Save the current song and the up-next queue as a playlist">
          <Icon name="queue" size={14} /> Save queue as playlist
        </button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 210px), 1fr));
    gap: clamp(16px, 2.2vw, 26px);
  }
  .ghost-tile {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  /* New playlist: a dashed hairline tile with an accent disc. */
  .ghost-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    width: 100%;
    aspect-ratio: 5 / 4;
    border-radius: 0;
    border: 1px dashed var(--line-strong);
    color: var(--fg-muted);
    transition:
      border-color var(--dur-2),
      color var(--dur-2),
      background-color var(--dur-2);
  }
  .ghost-btn:hover {
    border-color: var(--fg);
    color: var(--fg);
    background: var(--surface-hover);
  }
  .ghost-btn:focus-visible {
    border-radius: 0;
  }
  .plus {
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: var(--art-accent);
    color: color-mix(in oklab, var(--art-accent) 10%, #fff);
    transition: transform var(--dur-3) var(--ease-out);
  }
  .ghost-btn:hover .plus {
    transform: rotate(90deg);
  }
  .ghost-form {
    display: grid;
    gap: 10px;
    padding: 16px;
    aspect-ratio: 5 / 4;
    place-content: center;
    border: 1px dashed var(--fg);
  }
  .ghost-form input,
  .rename input {
    height: 38px;
    padding: 0 2px;
    border: 0;
    border-bottom: 1px solid var(--line-strong);
    border-radius: 0;
    background: transparent;
    color: var(--fg);
    font-family: var(--font-serif);
    font-size: 20px;
    min-width: 0;
  }
  .ghost-form input:focus-visible,
  .rename input:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: 2px;
    border-bottom-color: var(--fg);
  }
  .save-queue:hover:not(:disabled) {
    border-color: var(--l-queue, #a8741f);
  }
  :global([data-motion='reduced']) .plus {
    transition: none;
  }

  /* ---- detail ---- */
  .detail {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .detail-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .back {
    padding-left: 10px;
  }
  .kick.queue {
    color: var(--l-queue, #a8741f);
    opacity: 1;
  }
  .title {
    margin: 0;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: clamp(38px, 6cqi, 76px);
    line-height: 0.95;
    letter-spacing: -0.02em;
    cursor: text;
    overflow-wrap: anywhere;
  }
  .dot {
    color: var(--art-accent);
  }
  :global([data-theme='dark']) .dot {
    color: color-mix(in oklab, var(--art-accent) 60%, var(--fg));
  }
  .rename {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .rename input {
    flex: 1;
    height: 52px;
    font-size: clamp(26px, 4cqi, 40px);
  }
  .detail-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .confirm {
    display: inline-flex;
    gap: 8px;
  }
  .list {
    list-style: none;
    margin: 6px 0 0;
    padding: 0;
    display: grid;
    border-top: 1px solid var(--line-strong);
  }
  .detail-empty {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    margin-top: 6px;
    padding: 18px 20px;
    border: 1px dashed var(--line-strong);
  }
  .detail-empty > div {
    flex: 1 1 220px;
    min-width: 0;
  }
  .detail-empty h3 {
    margin: 0 0 2px;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: 26px;
    line-height: 1.05;
  }
  .detail-empty p {
    margin: 0;
    font-size: 13.5px;
    color: var(--fg-muted);
  }
  .empty-icon {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: var(--art-accent);
    color: color-mix(in oklab, var(--art-accent) 10%, #fff);
  }
  .grid-empty {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    margin-bottom: 16px;
    font-size: 14px;
    color: var(--fg-muted);
  }
  .grid-empty p {
    margin: 0;
  }
  .edit-hint {
    margin: 0 2px;
    font-size: 12.5px;
    color: var(--fg-muted);
  }
  .title-row {
    display: flex;
    align-items: center;
    gap: clamp(14px, 2vw, 22px);
    min-width: 0;
  }
  .title-col {
    flex: 1;
    min-width: 0;
  }
  .detail-cover {
    flex: none;
    width: clamp(72px, 9cqi, 112px);
    aspect-ratio: 1;
    border-radius: 0;
    overflow: hidden;
    outline: 1px solid var(--line-strong);
    outline-offset: 3px;
  }
  .detail-cover.queue {
    outline: 1px dashed var(--l-queue, #a8741f);
  }
  .sort {
    margin-bottom: 16px;
  }
  @container (max-width: 460px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
