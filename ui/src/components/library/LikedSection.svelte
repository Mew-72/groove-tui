<script lang="ts">
  import { cleanTitle } from '../../lib/format';
  import { library } from '../../lib/stores/library.svelte';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import LabelChips from './LabelChips.svelte';
  import LibraryRow from './LibraryRow.svelte';
  import {
    LIKED_SORTS,
    LIKED_SORT_LABELS,
    loadChoice,
    onRepeat,
    saveChoice,
    sortLiked,
    type LikedSort,
  } from '../../lib/library-view';

  const SORT_KEY = 'groove.likedSort';
  let sort = $state<LikedSort>(loadChoice(SORT_KEY, LIKED_SORTS, 'added'));
  function setSort(s: LikedSort) {
    sort = s;
    saveChoice(SORT_KEY, s);
  }

  // Play order follows the list as shown (in the chosen sort).
  const tracks = $derived(sortLiked(library.liked, sort).map((e) => e.track));
  const count = $derived(tracks.length);
  const few = $derived(count < 5);
  const current = $derived(player.track);

  // "Lately on repeat" comes from real listening history: the most-replayed recent song.
  // Falls back to the last song played; hidden when nothing has been played.
  let now = $state(Date.now());
  $effect(() => {
    const id = setInterval(() => (now = Date.now()), 5 * 60_000);
    return () => clearInterval(id);
  });
  const repeatPick = $derived(onRepeat(library.recent, now));
  const lastPlayed = $derived(library.recent[0]?.track ?? null);

  function playAll(shuffled = false) {
    if (tracks.length === 0) return;
    void player.playAll(tracks, 0, shuffled);
    ui.announce(shuffled ? 'Shuffling liked songs' : 'Playing liked songs');
  }
</script>

<div class="liked">
  {#if count > 0}
    <div class="hero">
      <!-- The count on an accent block, the actions on the paper beside it. -->
      <div class="slab" class:few>
        <div class="block" role="img" aria-label="{count} liked {count === 1 ? 'song' : 'songs'}">
          <span class="num">{count}</span>
          <span class="poster-label word">Liked {count === 1 ? 'song' : 'songs'}</span>
          <span class="disc" aria-hidden="true"></span>
        </div>
        <div class="slab-side">
          <span class="poster-label">Everything you kept</span>
          <div class="hero-actions">
            <button class="lbtn solid" onclick={() => playAll(false)}>
              <Icon name="play" size={14} /> Play all
            </button>
            <button class="lbtn" onclick={() => playAll(true)} disabled={count < 2}>
              <Icon name="shuffle" size={14} /> Shuffle
            </button>
          </div>
        </div>
      </div>

      {#if repeatPick || lastPlayed || current}
        <div class="hero-side">
          {#if repeatPick || lastPlayed}
            <div class="note">
              {#if repeatPick}
                <span class="poster-label">Lately on repeat · {repeatPick.plays} plays</span>
                <em class="note-title">{cleanTitle(repeatPick.track.title)}</em>
              {:else if lastPlayed}
                <span class="poster-label">Last played</span>
                <em class="note-title">{cleanTitle(lastPlayed.title)}</em>
              {/if}
            </div>
          {/if}
          {#if current}
            <div class="now">
              <span class="now-art">
                <Cover url={current.cover_url} cssPx={40}><Icon name="note" size={16} /></Cover>
              </span>
              <span class="now-text">
                <span class="poster-label">Now playing</span>
                <span class="now-title">{cleanTitle(current.title)}</span>
                <span class="now-sub">{current.artists || 'Unknown artist'}</span>
              </span>
            </div>
          {/if}
        </div>
      {/if}
    </div>

    {#if count > 1}
      <LabelChips caption="Sort" label="Sort liked songs" options={LIKED_SORTS} labels={LIKED_SORT_LABELS} value={sort} onselect={setSort} />
    {/if}

    <ul class="list">
      {#each tracks as track, i (track.id)}
        <!-- The row menu's Like entry reads "Remove from Liked" here. -->
        <LibraryRow {track} index={i} list={tracks} popoverAlign="right" />
      {/each}
    </ul>
  {:else}
    <div class="empty">
      <span class="empty-disc" aria-hidden="true"><Icon name="heart" size={26} /></span>
      <span class="poster-label">Nothing kept yet</span>
      <h3>No liked songs yet</h3>
      <p>Tap the <Icon name="heart" size={15} /> heart on any song to keep it here.</p>
      <button class="lbtn solid" onclick={() => ui.go('home')}>
        <Icon name="search" size={14} /> Find songs
      </button>
    </div>
  {/if}
</div>

<style>
  .liked {
    display: flex;
    flex-direction: column;
    gap: clamp(16px, 2.6vh, 26px);
  }
  .hero {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: clamp(14px, 2.4vw, 32px);
    align-items: stretch;
  }

  /* ---------- count slab: accent block + paper strip, framed by hairlines ---------- */
  .slab {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    border-top: 1px solid var(--line-strong);
    border-bottom: 1px solid var(--line-strong);
    min-width: 0;
  }
  .block {
    position: relative;
    display: grid;
    align-content: end;
    gap: 6px;
    min-width: clamp(130px, 18cqi, 200px);
    padding: clamp(14px, 2vw, 22px) clamp(16px, 2vw, 24px) 12px;
    background: var(--art-accent);
    color: color-mix(in oklab, var(--art-accent) 10%, #fff);
    overflow: hidden;
    transition: background-color var(--poster-fade);
  }
  .num {
    position: relative;
    z-index: 1;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: clamp(54px, 7cqi, 96px);
    line-height: 0.85;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }
  .word {
    position: relative;
    z-index: 1;
    opacity: 0.86;
  }
  .disc {
    position: absolute;
    right: -18%;
    top: -26%;
    width: 62%;
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--art-accent2);
    opacity: 0.85;
    transition: background-color var(--poster-fade);
  }
  .slab-side {
    display: grid;
    align-content: space-between;
    gap: 14px;
    padding: 12px 0 12px clamp(14px, 2vw, 22px);
    min-width: 0;
  }
  .hero-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  /* A handful of songs: a smaller slab, so it doesn't dwarf a short list. */
  .slab.few .num {
    font-size: clamp(40px, 5cqi, 64px);
  }
  .slab.few .block {
    min-width: clamp(110px, 14cqi, 160px);
    padding-top: 12px;
  }

  /* ---------- side notes: on repeat + now playing ---------- */
  .hero-side {
    display: grid;
    align-content: center;
    gap: 12px;
    min-width: 0;
  }
  .note {
    display: grid;
    gap: 4px;
    padding-left: 14px;
    border-left: 2px solid var(--art-accent);
    min-width: 0;
  }
  .note-title {
    font-family: var(--font-serif);
    font-style: italic;
    font-size: clamp(22px, 2.6cqi, 32px);
    line-height: 1.05;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .now {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
    min-width: 0;
  }
  .now-art {
    flex: none;
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    overflow: hidden;
    background: var(--surface-hover);
    color: var(--fg-muted);
  }
  .now-art :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .now-text {
    display: grid;
    gap: 1px;
    min-width: 0;
  }
  .now-title {
    font-size: 14px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .now-sub {
    font-size: var(--text-xs);
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* ---------- list ---------- */
  .list {
    list-style: none;
    margin: -6px 0 0;
    padding: 0;
    display: grid;
    border-top: 1px solid var(--line-strong);
  }
  /* Liked page: every row button (heart included) stays hidden until hover/focus. */
  .list :global(.row:not(:hover):not(:focus-within) .actions .like),
  .list :global(.row:not(:hover):not(:focus-within) .actions .act) {
    opacity: 0;
    transform: scale(0.8);
  }

  /* ---------- empty ---------- */
  .empty {
    display: grid;
    justify-items: start;
    gap: 10px;
    max-width: 460px;
    padding: clamp(10px, 4vh, 40px) 0;
    border-top: 1px solid var(--line-strong);
  }
  .empty-disc {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    margin-top: 16px;
    border-radius: 50%;
    background: var(--art-accent);
    color: color-mix(in oklab, var(--art-accent) 10%, #fff);
  }
  .empty h3 {
    margin: 0;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: clamp(30px, 4cqi, 44px);
    line-height: 1;
  }
  .empty p {
    margin: 0 0 4px;
    font-size: 14px;
    color: var(--fg-muted);
  }
  .empty p :global(svg) {
    display: inline-block;
    vertical-align: -2px;
  }

  @container (max-width: 760px) {
    .hero {
      grid-template-columns: 1fr;
    }
  }
  @container (max-width: 420px) {
    .slab {
      grid-template-columns: 1fr;
    }
    .block {
      grid-template-columns: auto 1fr;
      align-items: end;
      padding: 12px 14px;
    }
    .slab-side {
      padding-left: 0;
    }
  }
  @media (max-height: 640px) {
    .num,
    .slab.few .num {
      font-size: 44px;
    }
    .block {
      padding-top: 10px;
      padding-bottom: 10px;
    }
    .now {
      display: none;
    }
    .hero {
      gap: 10px;
    }
    .note-title {
      font-size: 22px;
    }
  }
</style>
