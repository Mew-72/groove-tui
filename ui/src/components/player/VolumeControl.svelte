<script lang="ts">
  import { player } from '../../lib/stores/player.svelte';
  import Icon from '../Icon.svelte';

  const shown = $derived(player.muted ? 0 : player.volume);
  const pct = $derived(Math.round(shown * 100));
</script>

<div class="volume">
  <button
    class="mute"
    aria-label={player.muted || player.volume === 0 ? 'Unmute' : 'Mute'}
    aria-pressed={player.muted}
    title="Mute (M)"
    onclick={() => player.toggleMute()}
  >
    <Icon name={player.muted || player.volume === 0 ? 'mute' : 'volume'} size={18} />
  </button>
  <input
    type="range"
    min="0"
    max="100"
    step="1"
    value={pct}
    aria-label="Volume"
    aria-valuetext="{pct}%"
    style:--fill="{pct}%"
    oninput={(e) => player.setVolume(Number(e.currentTarget.value) / 100)}
    onkeydown={(e) => e.stopPropagation()}
  />
</div>

<style>
  .volume {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--fg-muted);
  }
  .mute {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .mute:hover {
    color: var(--fg);
    transform: scale(1.08);
  }
  input[type='range'] {
    appearance: none;
    width: 76px;
    height: 18px;
    background: transparent;
    cursor: pointer;
  }
  input[type='range']::-webkit-slider-runnable-track {
    height: 3px;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--fg) var(--fill), var(--line-strong) var(--fill));
  }
  input[type='range']::-webkit-slider-thumb {
    appearance: none;
    width: 12px;
    height: 12px;
    margin-top: -4.5px;
    border-radius: 50%;
    background: var(--fg);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  input[type='range']:hover::-webkit-slider-thumb,
  input[type='range']:focus-visible::-webkit-slider-thumb {
    transform: scale(1.25);
  }
  input[type='range']:focus-visible {
    outline-offset: 2px;
  }
</style>
