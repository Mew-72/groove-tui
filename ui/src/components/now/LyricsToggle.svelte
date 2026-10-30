<script lang="ts">
  import { lyricsStore } from '../../lib/stores/lyrics.svelte';
</script>

<button
  class="toggle"
  class:on={lyricsStore.open}
  role="switch"
  aria-checked={lyricsStore.open}
  title="Lyrics (L)"
  onclick={() => lyricsStore.toggle()}
>
  <span class="label">Lyrics</span>
  <span class="track" aria-hidden="true"><span class="knob"></span></span>
</button>

<style>
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 6px 0 14px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--pill-line);
    font-size: 13px;
    font-weight: 600;
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .toggle:hover {
    transform: translateY(-1px);
  }
  .toggle:active {
    transform: scale(0.97);
  }
  .toggle:focus-visible {
    border-radius: var(--radius-pill);
  }
  .track {
    position: relative;
    width: 38px;
    height: 22px;
    border-radius: 999px;
    background: var(--line-strong);
    overflow: hidden;
  }
  .track::before {
    content: '';
    position: absolute;
    inset: 0;
    background: var(--fg);
    opacity: 0;
    transition: opacity var(--dur-2);
  }
  .on .track::before {
    opacity: 1;
  }
  .knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--bg);
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.3);
    transition: transform var(--dur-3) var(--ease-spring);
  }
  .on .knob {
    transform: translateX(16px);
  }
</style>
