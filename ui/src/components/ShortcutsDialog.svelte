<script lang="ts">
  /**
   * The keyboard shortcuts dialog: a native modal <dialog>, so focus is trapped inside, Esc
   * closes it, and focus goes back to whatever opened it. Opened by the ? key anywhere or the
   * link under the inline list on Settings > Shortcuts.
   */
  import { groupShortcuts } from '../lib/shortcut-list';
  import { shortcutsHelp } from '../lib/stores/shortcuts-help.svelte';
  import Icon from './Icon.svelte';

  const groups = groupShortcuts();
  const titleId = $props.id();
  let dialog: HTMLDialogElement | undefined = $state();

  $effect(() => {
    if (!dialog) return;
    if (shortcutsHelp.open && !dialog.open) dialog.showModal();
    else if (!shortcutsHelp.open && dialog.open) dialog.close();
  });

  // Backdrop click and the ? key close it too. Listeners (not attributes) keep the a11y lint
  // quiet: the dialog element itself is not an interactive control.
  $effect(() => {
    const el = dialog;
    if (!el) return;
    const onClick = (e: MouseEvent) => {
      if (e.target === el) shortcutsHelp.hide();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === '?') {
        e.preventDefault();
        shortcutsHelp.hide();
      }
    };
    el.addEventListener('click', onClick);
    el.addEventListener('keydown', onKey);
    return () => {
      el.removeEventListener('click', onClick);
      el.removeEventListener('keydown', onKey);
    };
  });
</script>

<dialog class="dlg" bind:this={dialog} aria-labelledby={titleId} onclose={() => shortcutsHelp.hide()}>
  <div class="inner grain">
    <header class="head">
      <div>
        <p class="caps eyebrow">Groove<span class="slash">/</span>33 · Keys</p>
        <h2 class="title" id={titleId}>Keyboard shortcuts</h2>
      </div>
      <button class="close" aria-label="Close" title="Close (Esc)" onclick={() => shortcutsHelp.hide()}>
        <Icon name="close" size={18} />
      </button>
    </header>

    <div class="groups">
      {#each groups as g (g.group)}
        <section class="group" aria-labelledby="{titleId}-{g.group}">
          <h3 class="group-title" id="{titleId}-{g.group}">{g.group}</h3>
          <dl>
            {#each g.items as s (s.action)}
              <div class="item">
                <dt>
                  {#each s.keys as k, i (i)}
                    {#if i > 0}<span class="sep" aria-hidden="true">{s.keys[0] === 'Shift' && i === 1 ? '+' : '/'}</span>{/if}
                    <kbd>{k}</kbd>
                  {/each}
                </dt>
                <dd>{s.action}</dd>
              </div>
            {/each}
          </dl>
        </section>
      {/each}
    </div>
    <p class="foot">Shortcuts are paused while you type in a field. Press <kbd>?</kbd> any time to see this list.</p>
  </div>
</dialog>

<style>
  .dlg {
    --d-ink: var(--art-ink);
    --d-muted: color-mix(in oklab, var(--art-ink) 64%, transparent);
    --d-line: color-mix(in oklab, var(--art-ink) 14%, transparent);
    --d-line-strong: color-mix(in oklab, var(--art-ink) 34%, transparent);
    width: min(680px, calc(100vw - 32px));
    max-height: calc(100vh - 48px);
    padding: 0;
    border: 1px solid var(--d-line-strong);
    border-radius: 0;
    background: var(--art-paper);
    color: var(--d-ink);
    box-shadow: 0 40px 100px -50px rgba(0, 0, 0, 0.6);
    overflow: auto;
  }
  .dlg[open] {
    animation: dlg-in var(--dur-3) var(--ease-out) both;
  }
  .dlg::backdrop {
    background: color-mix(in oklab, var(--art-ink) 42%, transparent);
  }
  .inner {
    padding: 20px clamp(20px, 4vw, 40px) 24px;
  }
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 22px;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--d-line-strong);
  }
  .eyebrow {
    margin: 0 0 8px;
    color: var(--d-muted);
    font-size: var(--text-2xs);
    font-weight: 500;
    letter-spacing: 0.14em;
  }
  .slash {
    opacity: 0.5;
    margin: 0 1px;
  }
  .title {
    margin: 0;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: clamp(36px, 6vw, 52px);
    line-height: 0.95;
    letter-spacing: -0.01em;
  }
  .close {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 0;
    border: 1px solid var(--d-line-strong);
    color: var(--d-ink);
    transition:
      background-color var(--dur-1),
      border-color var(--dur-1);
  }
  .close:hover {
    border-color: var(--d-ink);
    background: color-mix(in oklab, var(--art-ink) 7%, transparent);
  }
  .groups {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 22px 36px;
  }
  .group-title {
    margin: 0 0 4px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--d-line-strong);
    font-family: var(--font-sans);
    font-size: var(--text-2xs);
    font-weight: 500;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: var(--d-muted);
  }
  dl {
    display: grid;
    margin: 0;
  }
  .item {
    display: grid;
    grid-template-columns: 120px 1fr;
    align-items: baseline;
    gap: 12px;
    padding: 7px 0;
    font-size: 13px;
  }
  .item + .item {
    border-top: 1px solid var(--d-line);
  }
  dt,
  dd {
    margin: 0;
  }
  dt {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }
  .sep {
    color: var(--d-muted);
    font-size: 11px;
  }
  /* Hairline-boxed key caps. */
  kbd {
    display: inline-block;
    min-width: 22px;
    font-family: inherit;
    font-size: 10.5px;
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    text-align: center;
    padding: 2px 6px;
    border-radius: 0;
    border: 1px solid var(--d-line-strong);
    box-shadow: 0 1px 0 var(--d-line-strong);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .foot {
    margin: 22px 0 0;
    padding-top: 12px;
    border-top: 1px solid var(--d-line);
    font-size: var(--text-2xs);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--d-muted);
  }
  @keyframes dlg-in {
    from {
      opacity: 0;
      transform: translateY(8px) scale(0.98);
    }
  }
  :global([data-motion='reduced']) .dlg[open] {
    animation: none;
  }
</style>
