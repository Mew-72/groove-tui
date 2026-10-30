<script lang="ts">
  /**
   * Transport controls: timeline, then one row of [mini player · status] [prev play next] [volume].
   * No surface of its own: it sits in the footer of the Now Playing panel, which is the glass.
   */
  import { fly } from 'svelte/transition';
  import { formatTime } from '../../lib/format';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import ErrorNotice from '../ErrorNotice.svelte';
  import Icon from '../Icon.svelte';
  import MiniPlayerButton from '../MiniPlayerButton.svelte';
  import PlayPauseButton from './PlayPauseButton.svelte';
  import Scrubber from './Scrubber.svelte';
  import VolumeControl from './VolumeControl.svelte';

  const pos = $derived(player.scrubPreview ?? player.position());
  const elapsed = $derived(formatTime(pos));
  const remaining = $derived(player.duration > 0 ? `-${formatTime(Math.max(0, player.duration - pos))}` : '--:--');
  const d = $derived(ui.reducedMotion ? 0 : 1);
</script>

<section class="controls" aria-label="Playback controls">
  <div class="timeline">
    <time class="time" aria-hidden="true">{elapsed}</time>
    <Scrubber />
    <time class="time end" aria-hidden="true">{remaining}</time>
  </div>

  <div class="row">
    <div class="side">
      <MiniPlayerButton size={18} />
    </div>
    <div class="transport">
      <button class="icon-btn" aria-label="Previous track" title="Previous (Shift+←)" disabled={!player.track} onclick={() => player.previous()}>
        <Icon name="prev" size={22} />
      </button>
      <PlayPauseButton size={52} variant="solid" />
      <button
        class="icon-btn"
        aria-label="Next track"
        title="Next (Shift+→)"
        disabled={player.queue.length === 0}
        onclick={() => player.next()}
      >
        <Icon name="next" size={22} />
      </button>
    </div>
    <div class="side right">
      <VolumeControl />
    </div>
  </div>

  {#if player.lastError}
    <div class="error" transition:fly={{ y: 8 * d, duration: 260 * d }}>
      <ErrorNotice
        error={player.lastError}
        context="Playback"
        compact
        onretry={player.track ? () => player.track && player.play(player.track) : undefined}
        ondismiss={() => player.dismissError()}
      />
    </div>
  {/if}
</section>

<style>
  .controls {
    display: grid;
    gap: var(--space-4);
  }
  .timeline {
    display: grid;
    grid-template-columns: 44px 1fr 44px;
    align-items: center;
    gap: var(--space-3);
  }
  .time {
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--fg-muted);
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
    gap: var(--space-5);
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
      opacity var(--dur-2);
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

  /* Narrow panels: tighter transport, volume collapses to its mute button. */
  @container (width < 400px) {
    .transport {
      gap: var(--space-3);
    }
    .side.right :global(input[type='range']) {
      display: none;
    }
  }
</style>
