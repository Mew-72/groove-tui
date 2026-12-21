<script lang="ts">
  /**
   * Transport controls: timeline, then one row of [mini player · status] [prev play next] [volume].
   * No surface of its own: Now Playing sets it in a floating glass pill (--pc-gap tightens it).
   */
  import { fly } from 'svelte/transition';
  import { formatTime } from '../../lib/format';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import ErrorNotice from '../ErrorNotice.svelte';
  import Icon from '../Icon.svelte';
  import { repeatInfo } from '../../lib/player-ui';
  import MiniPlayerButton from '../MiniPlayerButton.svelte';
  import PlayPauseButton from './PlayPauseButton.svelte';
  import Scrubber from './Scrubber.svelte';
  import VolumeControl from './VolumeControl.svelte';

  const pos = $derived(player.scrubPreview ?? player.position());
  const elapsed = $derived(formatTime(pos));
  const total = $derived(player.duration > 0 ? formatTime(player.duration) : '--:--');
  const rep = $derived(repeatInfo(player.repeat));
  const d = $derived(ui.reducedMotion ? 0 : 1);
  const loading = $derived(player.loading);

  // Shuffle is a one-shot action on the upcoming queue: a short pulse confirms it ran.
  let shuffled = $state(0);
  function doShuffle() {
    void player.shuffleQueue();
    shuffled++;
    ui.flash('Queue shuffled');
  }
  function doRepeat() {
    void player.cycleRepeat();
    ui.flash(repeatInfo(player.repeat).short);
  }
</script>

<section class="controls" aria-label="Playback controls">
  <div class="timeline" class:loading>
    <time class="time" aria-hidden="true" title="Elapsed">{elapsed}</time>
    <Scrubber />
    <time class="time end" aria-hidden="true" title="Total length">{total}</time>
  </div>

  <div class="row">
    <div class="side">
      <MiniPlayerButton size={18} />
    </div>
    <div class="transport">
      <button
        class="icon-btn shuffle"
        aria-label="Shuffle upcoming queue"
        title={player.queue.length < 2 ? 'Shuffle queue (needs 2+ songs up next)' : 'Shuffle queue (S)'}
        disabled={player.queue.length < 2}
        onclick={doShuffle}
      >
        {#key shuffled}<span class="glyph" class:pulse={shuffled > 0}><Icon name="shuffle" size={19} /></span>{/key}
      </button>
      <button class="icon-btn" aria-label="Previous track" title="Previous (Shift+←)" disabled={!player.track} onclick={() => player.previous()}>
        <Icon name="prev" size={22} />
      </button>
      <span class="pp-wrap"><PlayPauseButton size={56} variant="solid" /></span>
      <button
        class="icon-btn"
        aria-label="Next track"
        title="Next (Shift+→)"
        disabled={player.queue.length === 0}
        onclick={() => player.next()}
      >
        <Icon name="next" size={22} />
      </button>
      <button
        class="icon-btn toggle"
        class:on={rep.on}
        class:one={player.repeat === 'one'}
        aria-label={rep.label}
        aria-pressed={rep.on}
        title="{rep.label} (R)"
        onclick={doRepeat}
      >
        <Icon name={rep.icon} size={19} />
        {#if player.repeat === 'one'}<span class="rep-badge" aria-hidden="true">1</span>{/if}
      </button>
    </div>
    <div class="side right">
      <VolumeControl />
    </div>
  </div>

</section>

<style>
  .controls {
    display: grid;
    gap: var(--pc-gap, var(--space-4));
  }
  .timeline {
    display: grid;
    grid-template-columns: minmax(44px, auto) 1fr minmax(44px, auto);
    align-items: center;
    gap: var(--space-3);
  }
  .time {
    font-size: 12px;
    font-weight: 500;
    letter-spacing: 0.06em;
    font-variant-numeric: tabular-nums;
    color: var(--np-fg-muted, var(--fg-muted));
  }
  /* The play button sits inside a thin tilted ellipse (the poster's ring motif). */
  .pp-wrap {
    position: relative;
    display: grid;
    place-items: center;
  }
  .pp-wrap::before {
    content: '';
    position: absolute;
    left: 50%;
    top: 50%;
    width: 92px;
    height: 40px;
    margin: -20px 0 0 -46px;
    border-radius: 50%;
    border: 1px solid var(--np-line-strong, var(--line-strong));
    rotate: -12deg;
    pointer-events: none;
  }
  .time.end {
    text-align: right;
  }
  /* Equal side columns keep the transport on the panel's centre line. */
  .row {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
  }
  .side {
    display: flex;
    align-items: center;
    min-width: 0;
    margin-left: -8px;
    color: var(--fg-muted);
  }
  .side.right {
    justify-content: flex-end;
    margin-left: 0;
    margin-right: -4px;
  }
  .transport {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  .icon-btn {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    color: var(--fg);
    transition:
      transform var(--dur-2) var(--ease-spring),
      opacity var(--dur-2),
      color var(--dur-2);
  }
  /* Secondary controls read quieter than the primary play button. */
  .icon-btn.toggle,
  .icon-btn.shuffle {
    width: 34px;
    height: 34px;
    color: var(--fg-muted);
  }
  .icon-btn.shuffle:hover:not(:disabled) {
    color: var(--fg);
  }
  /* Repeat's active state stays neutral chrome (colour is reserved for data): full-strength
     glyph on a tinted disc, a dot under it, and a "1" badge for repeat-one. */
  .icon-btn.toggle.on {
    color: var(--fg);
    background: color-mix(in srgb, var(--fg) 12%, transparent);
  }
  .rep-badge {
    position: absolute;
    top: 1px;
    right: 0;
    min-width: 12px;
    height: 12px;
    padding: 0 2px;
    border-radius: 6px;
    background: var(--fg);
    color: var(--bg);
    font-family: var(--font-pixel);
    font-size: 8px;
    line-height: 12px;
    text-align: center;
  }
  .glyph {
    display: grid;
  }
  .glyph.pulse {
    animation: shuffle-pulse 520ms var(--ease-out);
  }
  @keyframes shuffle-pulse {
    40% {
      transform: scale(1.25) rotate(-8deg);
    }
  }
  :global([data-motion='reduced']) .glyph.pulse {
    animation: none;
  }
  .timeline.loading .time {
    opacity: 0.5;
  }
  .icon-btn.toggle.on::after {
    content: '';
    position: absolute;
    bottom: 2px;
    width: 3px;
    height: 3px;
    border-radius: 50%;
    background: currentColor;
  }
  .icon-btn.toggle {
    position: relative;
  }
  .icon-btn:hover:not(:disabled) {
    transform: scale(1.1);
  }
  .icon-btn:active:not(:disabled) {
    transform: scale(0.9);
  }
  .icon-btn:disabled {
    opacity: 0.3;
  }
  .icon-btn:focus-visible {
    border-radius: 50%;
  }

  /* Narrow panels (< 420px): keep every transport control, tighten the gap, and collapse the
     volume to its mute button (the slider hides, the icon stays and opens it on click). */
  @container (width < 420px) {
    .transport {
      gap: var(--space-3);
    }
    .side.right :global(input[type='range']) {
      display: none;
    }
  }
</style>
