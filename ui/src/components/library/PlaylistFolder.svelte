<script lang="ts">
  /**
   * One playlist tile: the Svelte Bits Folder with the playlist's covers on its papers (the
   * front paper carries a 2x2 mosaic when there are four distinct covers). The whole card opens
   * the playlist; Play plays it; the three-dot menu holds Rename / Edit songs / Share / Delete.
   * Saved queues get an amber folder and a "Saved queue" tag so they read apart from playlists.
   */
  import type { Playlist } from '../../lib/ipc';
  import { isQueuePlaylist } from '../../lib/library-view';
  import { library, type PlaylistIntent } from '../../lib/stores/library.svelte';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Folder from '../bits/Folder.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import MoreMenu, { type MenuEntry } from './MoreMenu.svelte';
  import PlaylistCover from './PlaylistCover.svelte';

  let { playlist, onOpen }: { playlist: Playlist; onOpen: (id: string, intent?: PlaylistIntent) => void } = $props();

  const tracks = $derived(playlist.tracks);
  const count = $derived(tracks.length);
  const queue = $derived(isQueuePlaylist(playlist));
  let hover = $state(false);
  let confirmingDelete = $state(false);

  function play(shuffled = false) {
    if (count === 0) return;
    void player.playAll(tracks, 0, shuffled);
    ui.announce(`${shuffled ? 'Shuffling' : 'Playing'} ${playlist.name}`);
  }

  async function doDelete() {
    const name = playlist.name;
    confirmingDelete = false;
    await library.deletePlaylist(playlist.id);
    ui.announce(`Deleted ${name}`);
  }

  const menu = $derived<MenuEntry[]>([
    { label: 'Open', icon: 'list', onSelect: () => onOpen(playlist.id) },
    { label: 'Play', icon: 'play', onSelect: () => play(false), disabled: count === 0 },
    { label: 'Shuffle', icon: 'shuffle', onSelect: () => play(true), disabled: count < 2 },
    { label: 'Rename', icon: 'edit', onSelect: () => onOpen(playlist.id, 'rename'), divider: true },
    { label: 'Edit songs', icon: 'grip', onSelect: () => onOpen(playlist.id, 'edit'), disabled: count === 0 },
    { label: 'Share (copy list)', icon: 'share', onSelect: () => void library.sharePlaylist(playlist.id), disabled: count === 0 },
    { label: 'Delete', icon: 'trash', onSelect: () => (confirmingDelete = true), danger: true, divider: true },
  ]);
</script>

{#snippet paper(url: string | null | undefined)}
  <span class="paper-art" class:queue>
    <Cover {url} cssPx={160} eager>
      <span class="paper-ph"><Icon name="note" size={18} /></span>
    </Cover>
  </span>
{/snippet}
{#snippet back()}{@render paper(tracks[2]?.cover_url)}{/snippet}
{#snippet middle()}{@render paper(tracks[1]?.cover_url)}{/snippet}
{#snippet front()}<PlaylistCover {tracks} cssPx={160} {queue} />{/snippet}

<div
  class="tile"
  class:queue
  role="group"
  aria-label="{playlist.name}{queue ? ', saved queue' : ''}"
  onpointerenter={() => (hover = true)}
  onpointerleave={() => (hover = false)}
  onfocusin={() => (hover = true)}
  onfocusout={() => (hover = false)}
>
  <!-- Stretched hit area: the whole card opens the playlist. Play and the menu sit above it. -->
  <button class="hit" onclick={() => onOpen(playlist.id)} aria-label="Open {playlist.name}" title="Open {playlist.name}"></button>

  <div class="folder-wrap">
    <!-- Upstream order: paper 0 sits at the back, paper 2 (the widest) in front. -->
    <Folder
      color={queue ? '#A8741F' : 'var(--art-accent)'}
      size={1.7}
      interactive={false}
      peek={hover}
      items={[count > 2 ? back : null, count > 1 ? middle : null, count > 0 ? front : null]}
    />
  </div>

  <div class="meta">
    <span class="name">
      <span class="l2 poster-label">
        {#if queue}<span class="tag"><Icon name="queue" size={11} /> Saved queue</span>{/if}
        {count} {count === 1 ? 'song' : 'songs'}
      </span>
      <span class="l1">{playlist.name}</span>
    </span>
    <span class="tools">
      <button class="lbtn solid play" onclick={() => play(false)} disabled={count === 0} aria-label="Play {playlist.name}">
        <Icon name="play" size={13} /> Play
      </button>
      <MoreMenu label="More actions for {playlist.name}" items={menu} tone="card" />
    </span>
  </div>

  {#if confirmingDelete}
    <div class="confirm" role="alertdialog" aria-label="Delete {playlist.name}?">
      <p>Delete <strong>{playlist.name}</strong>?</p>
      <div class="confirm-actions">
        <button class="lbtn danger" onclick={doDelete}>Delete</button>
        <button class="lbtn" onclick={() => (confirmingDelete = false)}>Keep</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .tile {
    position: relative;
    display: grid;
    justify-items: center;
    gap: 16px;
    /* Room above the folder for the papers. */
    padding: 64px 14px 12px;
    /* A hairline-framed paper tile, square corners. */
    border: 1px solid var(--line-strong, rgba(0, 0, 0, 0.3));
    border-radius: 0;
    background: var(--l-sheet, var(--lib-card));
    color: var(--fg);
    transition:
      border-color var(--dur-2) var(--ease-out),
      background-color var(--poster-fade, 0.6s ease);
  }
  .tile:hover,
  .tile:focus-within {
    border-color: var(--fg);
  }
  /* Saved queues: an amber-tinted sheet with a dashed amber edge, on top of the amber folder. */
  .tile.queue {
    background: color-mix(in oklab, var(--l-sheet, var(--lib-card)) 88%, #a8741f);
    border-style: dashed;
    border-color: color-mix(in srgb, #a8741f 75%, transparent);
  }
  .tile.queue:hover,
  .tile.queue:focus-within {
    border-color: #a8741f;
  }
  .hit {
    position: absolute;
    inset: 0;
    z-index: 1;
    border-radius: 0;
    cursor: pointer;
  }
  .hit:focus-visible {
    border-radius: 0;
  }
  .folder-wrap {
    display: grid;
    place-items: center;
    pointer-events: none;
  }
  .paper-art {
    display: block;
    width: 100%;
    height: 100%;
    background: var(--pc-bg, var(--lib-teal-2));
    color: #eafcff;
  }
  .paper-art.queue {
    background: #a8741f;
  }
  .paper-art :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .paper-ph {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
  }
  .meta {
    justify-self: stretch;
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 10px;
    min-width: 0;
    padding-top: 10px;
    border-top: 1px solid var(--line, rgba(0, 0, 0, 0.14));
  }
  .name {
    display: grid;
    gap: 3px;
    min-width: 0;
    text-align: left;
    pointer-events: none;
  }
  .l1 {
    font-family: var(--font-serif);
    font-size: 22px;
    font-weight: 400;
    line-height: 1.05;
    letter-spacing: -0.01em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tile:hover .l1 {
    text-decoration: underline;
    text-decoration-thickness: 1px;
    text-underline-offset: 4px;
  }
  .l2 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 1px 6px;
    background: #a8741f;
    color: #fff8ec;
  }
  .tools {
    position: relative;
    z-index: 2;
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .play {
    min-height: 32px;
    padding: 0 11px;
  }
  .confirm {
    position: absolute;
    inset: 0;
    z-index: 3;
    display: grid;
    place-content: center;
    gap: 12px;
    padding: 16px;
    background: color-mix(in oklab, var(--l-sheet, var(--lib-card)) 94%, transparent);
    text-align: center;
  }
  .confirm p {
    margin: 0;
    font-family: var(--font-serif);
    font-size: 22px;
    line-height: 1.1;
    overflow-wrap: anywhere;
  }
  .confirm-actions {
    display: flex;
    justify-content: center;
    gap: 8px;
  }
</style>
