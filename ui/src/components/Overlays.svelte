<script lang="ts">
  import { fly, fade } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { player } from '../lib/stores/player.svelte';
  import { ui } from '../lib/stores/ui.svelte';
  import ErrorNotice from './ErrorNotice.svelte';

  const d = $derived(ui.reducedMotion ? 0 : 1);
  // The player card shows errors itself on the Now Playing page.
  const toast = $derived(ui.page !== 'now' ? player.lastError : null);
</script>

{#if ui.hud}
  {#key ui.hud.id}
    <div class="hud" role="status" in:fly={{ y: 8 * d, duration: 200 * d, easing: cubicOut }} out:fade={{ duration: 180 * d }}>
      {ui.hud.text}
    </div>
  {/key}
{/if}

{#if toast}
  <div class="toast" transition:fly={{ x: 24 * d, duration: 320 * d, easing: cubicOut }}>
    <ErrorNotice
      error={toast}
      context="Playback"
      onretry={player.track ? () => player.track && player.play(player.track) : undefined}
      ondismiss={() => player.dismissError()}
    />
  </div>
{/if}

<style>
  .hud {
    position: fixed;
    left: 50%;
    top: 68px;
    z-index: 50;
    margin-left: -80px;
    width: 160px;
    padding: 10px 14px;
    border-radius: var(--radius-pill);
    background: var(--panel);
    color: var(--panel-fg);
    text-align: center;
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }
  .toast {
    position: fixed;
    right: 24px;
    bottom: 24px;
    z-index: 40;
    width: min(400px, calc(100vw - 48px));
    background: var(--bg);
    border-radius: var(--radius-m);
    box-shadow: 0 24px 48px -12px rgba(0, 0, 0, 0.35);
  }
</style>
