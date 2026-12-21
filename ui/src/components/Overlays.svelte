<script lang="ts">
  import { fly, fade } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { player } from '../lib/stores/player.svelte';
  import { ui } from '../lib/stores/ui.svelte';
  import ErrorNotice from './ErrorNotice.svelte';
  import ShortcutsDialog from './ShortcutsDialog.svelte';

  const d = $derived(ui.reducedMotion ? 0 : 1);
  // A playback problem is a centred popup on every page: Retry or Dismiss, Esc dismisses.
  const failure = $derived(player.lastError);

  /** Opens the node as a modal <dialog> (focus trap, inert page) and focuses Retry. */
  function modal(node: HTMLDialogElement) {
    node.showModal();
    node.querySelector<HTMLElement>('.btn.solid, .btn')?.focus();
    return {
      destroy() {
        if (node.open) node.close();
      },
    };
  }
</script>

<ShortcutsDialog />

{#if ui.hud}
  {#key ui.hud.id}
    <div class="hud" role="status" in:fly={{ y: 8 * d, duration: 200 * d, easing: cubicOut }} out:fade={{ duration: 180 * d }}>
      {ui.hud.text}
    </div>
  {/key}
{/if}

{#if failure}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <dialog
    class="fail"
    use:modal
    aria-label="Playback problem"
    data-motion-free
    oncancel={(e) => {
      e.preventDefault();
      player.dismissError();
    }}
    onclick={(e) => {
      if (e.target === e.currentTarget) player.dismissError();
    }}
    transition:fade={{ duration: 160 * d }}
  >
    <div class="fail-card">
      <ErrorNotice
        error={failure}
        context="Playback"
        onretry={player.track
          ? () => {
              const t = player.track;
              player.dismissError();
              if (t) void player.play(t);
            }
          : undefined}
        ondismiss={() => player.dismissError()}
      />
    </div>
  </dialog>
{/if}

<style>
  /* Flash chip (volume, seek, ...): paper with a hairline, tiny tracked caps. */
  .hud {
    position: fixed;
    left: 50%;
    top: 68px;
    z-index: 50;
    margin-left: -90px;
    width: 180px;
    padding: 9px 14px;
    border: 1px solid color-mix(in oklab, var(--art-ink) 34%, transparent);
    border-radius: 0;
    background: var(--art-paper);
    color: var(--art-ink);
    box-shadow: 0 18px 40px -24px rgba(0, 0, 0, 0.45);
    text-align: center;
    font-size: var(--text-2xs);
    font-weight: 500;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }
  /* Centred popup: a dimmed page behind, the notice on paper in the middle. */
  .fail {
    position: fixed;
    inset: 0;
    margin: auto;
    width: min(520px, calc(100vw - 32px));
    max-height: calc(100dvh - 32px);
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--art-ink);
    overflow: visible;
  }
  .fail::backdrop {
    background: color-mix(in oklab, var(--art-ink) 46%, transparent);
    backdrop-filter: blur(3px);
  }
  .fail-card {
    max-height: calc(100dvh - 32px);
    overflow-y: auto;
    background: var(--art-paper);
    box-shadow: 0 40px 90px -30px rgba(0, 0, 0, 0.6);
    animation: fail-in 220ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  @keyframes fail-in {
    from {
      opacity: 0;
      transform: translateY(10px) scale(0.985);
    }
  }
</style>
