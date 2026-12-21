<script lang="ts">
  /** "Add to playlist" checklist + create-and-add field, for use inside a MoreMenu. */
  import type { Track } from '../../lib/ipc';
  import { library } from '../../lib/stores/library.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';

  let { track, onDone }: { track: Track; onDone: () => void } = $props();

  const groupId = $props.id();
  let newName = $state('');
  let creating = $state(false);

  const inPlaylist = (id: string) => library.playlist(id)?.tracks.some((t) => t.id === track.id) ?? false;

  function toggle(id: string) {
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
      newName = '';
      ui.announce(`Created ${name} with this song`);
      ui.flash(`Added to ${name}`);
      onDone();
    }
  }
</script>

<div class="poster-menu-rule" role="separator"></div>
<p class="poster-menu-label" id="{groupId}-pl">Add to playlist</p>
<div role="group" aria-labelledby="{groupId}-pl">
  {#each library.playlists as p (p.id)}
    {@const checked = inPlaylist(p.id)}
    <button class="poster-menu-item" role="menuitemcheckbox" aria-checked={checked} onclick={() => toggle(p.id)}>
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
  <input bind:value={newName} class="new-input" type="text" maxlength="80" placeholder="New playlist…" aria-label="New playlist name" />
  <button class="new-go" type="submit" disabled={!newName.trim() || creating} aria-label="Create playlist and add this song" title="Create and add">
    <Icon name="plus" size={15} />
  </button>
</form>

<style>
  /* Inside a .poster-menu: items, label and rule come from styles/hero.css (--pop-* vars). */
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
</style>
