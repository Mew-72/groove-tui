<script lang="ts">
  import type { Track } from '../../lib/ipc';
  import { cleanTitle, formatTime } from '../../lib/format';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';

  let { track, index }: { track: Track; index: number } = $props();

  const display = $derived(track.from_youtube ? cleanTitle(track.title) : track.title);
  const current = $derived(player.track?.id === track.id);
  const live = $derived(current && player.status === 'playing');
  const queued = $derived(player.queue.some((t) => t.id === track.id));
  let coverFailed = $state(false);
  let justAdded = $state(false);
  let addedTimer: ReturnType<typeof setTimeout> | undefined;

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
    justAdded = true;
    clearTimeout(addedTimer);
    addedTimer = setTimeout(() => (justAdded = false), 1400);
  }

  const details = $derived(
    [track.artists, track.duration_secs ? formatTime(track.duration_secs) : null].filter(Boolean).join(' · '),
  );
</script>

<li class="row" class:current style:--i={index}>
  <button
    class="main"
    onclick={play}
    aria-label="{current && live ? 'Pause' : 'Play'} {display}{track.artists ? ` by ${track.artists}` : ''}"
    title={track.title}
  >
    <span class="thumb">
      {#if track.cover_url && !coverFailed}
        <img src={track.cover_url} alt="" loading="lazy" decoding="async" onerror={() => (coverFailed = true)} />
      {:else}
        <span class="thumb-fallback"><Icon name={track.from_youtube ? 'video' : 'note'} size={16} /></span>
      {/if}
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
      {#if details}<span class="sub">{details}</span>{/if}
    </span>
  </button>
  <button
    class="add"
    class:done={justAdded || queued}
    aria-label={queued ? `${display} is in the queue` : `Add ${display} to the queue`}
    title={queued ? 'In queue' : 'Add to queue'}
    onclick={add}
  >
    <span class="add-icon plus"><Icon name="plus" size={16} /></span>
    <span class="add-icon check"><Icon name="check" size={16} /></span>
  </button>
</li>

<style>
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 4px;
    border-radius: var(--radius-m);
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
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 7px 8px;
    border-radius: var(--radius-m);
    text-align: left;
  }
  .thumb {
    position: relative;
    flex: none;
    width: 42px;
    height: 42px;
    border-radius: var(--radius-s);
    overflow: hidden;
    background: var(--surface-hover);
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: transform var(--dur-3) var(--ease-out);
  }
  .row:hover .thumb img {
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
    font-size: 12.5px;
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .add {
    position: relative;
    flex: none;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    margin-right: 6px;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
    opacity: 0;
    transform: scale(0.8);
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-3) var(--ease-spring);
  }
  .row:hover .add,
  .row:focus-within .add,
  .add.done {
    opacity: 1;
    transform: none;
  }
  .add:active {
    transform: scale(0.9);
  }
  .add:focus-visible {
    border-radius: 50%;
  }
  .add-icon {
    grid-area: 1 / 1;
    transition:
      transform var(--dur-3) var(--ease-spring),
      opacity var(--dur-2);
  }
  .check {
    opacity: 0;
    transform: scale(0.4) rotate(-45deg);
  }
  .done .plus {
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
