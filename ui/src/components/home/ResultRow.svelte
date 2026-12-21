<script lang="ts">
  import type { Track } from '../../lib/ipc';
  import { cleanTitle, formatTime } from '../../lib/format';
  import { KIND_LABEL, resultKind } from '../../lib/search-view';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import LikeButton from '../library/LikeButton.svelte';
  import RowMenu from './RowMenu.svelte';
  import { plate } from './poster';

  let { track, index }: { track: Track; index: number } = $props();

  const display = $derived(track.from_youtube ? cleanTitle(track.title) : track.title);
  const kind = $derived(resultKind(track));
  const current = $derived(player.track?.id === track.id);
  const live = $derived(current && player.status === 'playing');
  const queued = $derived(player.queue.some((t) => t.id === track.id));
  const duration = $derived(track.duration_secs ? formatTime(track.duration_secs) : null);
  let justAdded = $state(false);
  let addedTimer: ReturnType<typeof setTimeout> | undefined;
  let justNext = $state(false);
  let nextTimer: ReturnType<typeof setTimeout> | undefined;

  function play() {
    if (current && (player.status === 'playing' || player.status === 'paused')) {
      void player.togglePlay();
      return;
    }
    void player.play(track);
    ui.announce(`Loading ${display}`);
  }

  function add() {
    void player.enqueue(track);
    ui.announce(`Added ${display} to the queue`);
    ui.flash(`Added to queue`);
    justAdded = true;
    clearTimeout(addedTimer);
    addedTimer = setTimeout(() => (justAdded = false), 1400);
  }

  function playNext() {
    void player.playNext(track);
    ui.announce(`${display} will play next`);
    ui.flash(`Playing next`);
    justNext = true;
    clearTimeout(nextTimer);
    nextTimer = setTimeout(() => (justNext = false), 1400);
  }

  const playLabel = $derived(
    `${current && live ? 'Pause' : 'Play'} ${display}${track.artists ? ` by ${track.artists}` : ''}, ${KIND_LABEL[kind].toLowerCase()}${duration ? `, ${duration}` : ''}`,
  );
</script>

<!-- The main button is stretched over the whole row (::after), so a click anywhere that is not
     one of the action buttons plays the track. The actions sit above it. -->
<li class="row" class:current style:--i={index}>
  <button class="main" onclick={play} aria-label={playLabel} title="{current && live ? 'Pause' : 'Play'}: {track.title}">
    <span class="num" aria-hidden="true">{plate(index)}</span>
    <span class="thumb">
      <Cover url={track.cover_url} cssPx={42} eager={index < 6} priority={index < 6}>
        <span class="thumb-fallback"><Icon name={kind === 'video' ? 'video' : 'note'} size={16} /></span>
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
      <span class="sub">
        <span class="kind {kind}" title={kind === 'video' ? 'Video from YouTube' : 'Song from YouTube Music'}>
          <Icon name={kind === 'video' ? 'video' : 'note'} size={11} stroke={2} />{KIND_LABEL[kind]}
        </span>
        {#if track.artists}<span class="artists">{track.artists}</span>{/if}
      </span>
    </span>
    {#if duration}<span class="dur">{duration}</span>{/if}
  </button>
  <div class="actions">
    <LikeButton {track} size={15} variant="ring" />
    <button
      class="act next"
      class:done={justNext}
      aria-label="Play {display} next"
      title="Play next"
      onclick={playNext}
    >
      <span class="act-icon glyph"><Icon name="playNext" size={16} /></span>
      <span class="act-icon check"><Icon name="check" size={15} /></span>
    </button>
    <button
      class="act add"
      class:done={justAdded || queued}
      aria-label={queued ? `${display} is in the queue. Add again` : `Add ${display} to the queue`}
      title={queued ? 'In queue (add again)' : 'Add to queue'}
      onclick={add}
    >
      <span class="act-icon glyph"><Icon name="queue" size={16} /></span>
      <span class="act-icon check"><Icon name="check" size={16} /></span>
    </button>
    <RowMenu {track} {display} onPlayNow={play} onPlayNext={playNext} onAddToQueue={add} />
  </div>
</li>

<style>
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 4px;
    border-bottom: 1px solid var(--line);
    cursor: pointer;
    animation: row-in var(--dur-3) var(--ease-out) both;
    animation-delay: calc(min(var(--i), 12) * 32ms);
  }
  /* Hover wash: a pseudo-element faded in with opacity. */
  .row::before {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--surface-hover);
    opacity: 0;
    transform: scaleX(0.985);
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-3) var(--ease-out);
    pointer-events: none;
  }
  .row:hover::before,
  .row:focus-within::before,
  .row.current::before {
    opacity: 1;
    transform: none;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 7px 8px;
    text-align: left;
  }
  .num {
    flex: none;
    width: 2ch;
    font-size: 11px;
    letter-spacing: 0.06em;
    font-variant-numeric: tabular-nums;
    color: var(--fg-faint);
    transition: color var(--dur-2);
  }
  .row:hover .num,
  .row.current .num {
    color: var(--art-accent, var(--fg));
  }
  @container results (max-width: 440px) {
    .num {
      display: none;
    }
  }
  /* Stretch the hit area over the whole row (the row is the positioned ancestor). */
  .main::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  .main:focus-visible {
    outline: none;
  }
  .main:focus-visible::after {
    outline: var(--focus-width, 2px) solid var(--focus, currentColor);
    outline-offset: -2px;
  }
  .thumb {
    position: relative;
    flex: none;
    width: 42px;
    height: 42px;
    border-radius: 2px;
    overflow: hidden;
    background: var(--surface-hover);
  }
  .thumb :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition:
      transform var(--dur-3) var(--ease-out),
      opacity var(--dur-3) var(--ease-out);
  }
  .row:hover .thumb :global(img) {
    transform: scale(1.08);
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
  .thumb-overlay :global(svg) {
    transform: scale(0.6);
    transition: transform var(--dur-3) var(--ease-spring);
  }
  .row:hover .thumb-overlay,
  .main:focus-visible .thumb-overlay,
  .current .thumb-overlay {
    opacity: 1;
  }
  .row:hover .thumb-overlay :global(svg),
  .main:focus-visible .thumb-overlay :global(svg) {
    transform: scale(1);
  }
  .text {
    flex: 1;
    display: grid;
    min-width: 0;
    transition: transform var(--dur-3) var(--ease-out);
  }
  .row:hover .text {
    transform: translateX(4px);
  }
  .title {
    font-size: 15px;
    font-weight: 550;
    letter-spacing: -0.015em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-size: 12.5px;
    color: var(--fg-muted);
  }
  .kind {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 16px;
    padding: 0 5px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--line-strong);
    font-size: 10px;
    font-weight: 600;
    letter-spacing: var(--tracking-caps);
    text-transform: uppercase;
    line-height: 1;
  }
  .kind.video {
    border-style: dashed;
  }
  .artists {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dur {
    flex: none;
    margin-left: auto;
    padding-left: 8px;
    min-width: 4ch;
    text-align: right;
    font-size: 12.5px;
    color: var(--fg-muted);
    font-variant-numeric: tabular-nums;
  }
  .actions {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 4px;
    margin-right: 6px;
    cursor: default;
  }
  /* The like heart reveals with the other actions (and stays when liked). */
  .actions :global(.like.ring) {
    opacity: 0;
    transform: scale(0.8);
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-3) var(--ease-spring),
      border-color var(--dur-2),
      color var(--dur-2);
  }
  .row:hover .actions :global(.like.ring),
  .row:focus-within .actions :global(.like.ring),
  .row:has(:global([aria-expanded='true'])) .actions :global(.like.ring),
  .actions :global(.like.on) {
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
    opacity: 0;
    transform: scale(0.8);
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-3) var(--ease-spring),
      border-color var(--dur-2);
  }
  .row:hover .act,
  .row:focus-within .act,
  .row:has(:global([aria-expanded='true'])) .act,
  .act.done {
    opacity: 1;
    transform: none;
  }
  /* No hover on touch screens: keep the actions on show. */
  @media (hover: none) {
    .act,
    .actions :global(.like.ring) {
      opacity: 1;
      transform: none;
    }
  }
  .act:hover:not(.done) {
    border-color: var(--fg);
    transform: scale(1.06);
  }
  .act:active {
    transform: scale(0.9);
  }
  .act:focus-visible {
    border-radius: 50%;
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
  .done .glyph {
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
</style>
