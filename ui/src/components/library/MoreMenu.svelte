<script module lang="ts">
  import type { IconName } from '../Icon.svelte';

  export interface MenuEntry {
    label: string;
    icon: IconName;
    onSelect: () => void;
    /** Shown as a checkable item (aria-checked). */
    checked?: boolean;
    danger?: boolean;
    disabled?: boolean;
    /** Draw a separator above this entry. */
    divider?: boolean;
  }
</script>

<script lang="ts">
  /**
   * The Library's three-dot menu (song rows and playlist cards). A top-layer popover, so a
   * scrolling list never clips it: the browser handles Esc, click-outside and focus return.
   * Arrow keys / Home / End move between items. `extra` renders below the items (e.g. the
   * playlist checklist) and receives `close`.
   */
  import type { Snippet } from 'svelte';
  import { menuPosition, nextMenuIndex } from '../../lib/menu-position';
  import Icon from '../Icon.svelte';

  let {
    label,
    items,
    extra,
    tone = 'plain',
  }: {
    /** Accessible name, e.g. "More actions for Low Orbit". */
    label: string;
    items: MenuEntry[];
    extra?: Snippet<[close: () => void]>;
    /** 'card' = sits on a coloured card (solid chip). */
    tone?: 'plain' | 'card';
  } = $props();

  const menuId = $props.id();
  let trigger: HTMLButtonElement | undefined = $state();
  let panel: HTMLDivElement | undefined = $state();
  let open = $state(false);

  function place() {
    if (!trigger || !panel) return;
    const r = trigger.getBoundingClientRect();
    const size = { width: panel.offsetWidth || 240, height: panel.offsetHeight || 300 };
    const pos = menuPosition(r, size, { width: window.innerWidth, height: window.innerHeight });
    panel.style.top = `${pos.top}px`;
    panel.style.left = `${pos.left}px`;
  }

  function onToggle(e: ToggleEvent) {
    open = e.newState === 'open';
    if (!open) return;
    place();
    panel?.querySelector<HTMLElement>('[role^="menuitem"]:not(:disabled)')?.focus();
  }

  // A fixed menu would drift from its trigger when the list scrolls or the window resizes.
  $effect(() => {
    if (!open) return;
    const hide = (e: Event) => {
      if (panel && e.target instanceof Node && panel.contains(e.target)) return;
      panel?.hidePopover();
    };
    window.addEventListener('scroll', hide, true);
    window.addEventListener('resize', hide);
    return () => {
      window.removeEventListener('scroll', hide, true);
      window.removeEventListener('resize', hide);
    };
  });

  function close() {
    panel?.hidePopover();
  }

  function run(entry: MenuEntry) {
    close();
    entry.onSelect();
  }

  function onKeyDown(e: KeyboardEvent) {
    if (!panel) return;
    // Keep the app's global shortcuts (volume on arrows, page keys) out of the menu.
    e.stopPropagation();
    if (e.target instanceof HTMLInputElement) return;
    const all = [...panel.querySelectorAll<HTMLElement>('[role^="menuitem"]:not(:disabled)')];
    const next = nextMenuIndex(all.indexOf(document.activeElement as HTMLElement), all.length, e.key);
    if (next === null) return;
    e.preventDefault();
    all[next]?.focus();
  }
</script>

<button
  class="more {tone}"
  class:open
  bind:this={trigger}
  popovertarget={menuId}
  aria-label={label}
  aria-haspopup="menu"
  aria-expanded={open}
  title="More actions"
  onclick={(e) => e.stopPropagation()}
>
  <Icon name="more" size={18} stroke={2.6} />
</button>

<div
  class="menu poster-menu"
  id={menuId}
  popover="auto"
  role="menu"
  tabindex="-1"
  aria-label={label}
  bind:this={panel}
  onbeforetoggle={(e) => e.newState === 'open' && place()}
  ontoggle={onToggle}
  onkeydown={onKeyDown}
>
  {#each items as entry (entry.label)}
    {#if entry.divider}<div class="poster-menu-rule" role="separator"></div>{/if}
    <button
      class="poster-menu-item"
      class:poster-menu-item--danger={entry.danger}
      role={entry.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
      aria-checked={entry.checked}
      disabled={entry.disabled}
      onclick={() => run(entry)}
    >
      <span class="ico" class:on={entry.checked}><Icon name={entry.icon} size={16} /></span>
      <span>{entry.label}</span>
    </button>
  {/each}
  {#if extra}{@render extra(close)}{/if}
</div>

<style>
  .more {
    position: relative;
    flex: none;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    color: var(--fg);
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-2) var(--ease-spring),
      background var(--dur-2);
  }
  .more.plain:hover,
  .more.plain.open {
    background: var(--surface-hover);
  }
  /* On a paper tile: a square hairline chip. */
  .more.card {
    width: 32px;
    height: 32px;
    border-radius: 0;
    border: 1px solid color-mix(in oklab, currentColor 34%, transparent);
    color: inherit;
  }
  .more.card:hover,
  .more.card.open {
    border-color: currentColor;
    background: color-mix(in oklab, currentColor 7%, transparent);
  }
  .more.card:focus-visible {
    border-radius: 0;
  }
  .more:active {
    transform: scale(0.9);
  }
  .more:focus-visible {
    border-radius: 50%;
  }
  /* Surface, items and rules come from .poster-menu in styles/hero.css; placement stays here. */
  .menu {
    --pop-min-w: 240px;
    position: fixed;
    inset: auto;
    margin: 0;
    width: 240px;
    max-height: min(440px, calc(100vh - 16px));
    overflow-y: auto;
  }
  .menu:popover-open {
    animation: menu-in var(--dur-2) var(--ease-out) both;
  }
  .ico {
    display: grid;
    place-items: center;
    flex: none;
    color: var(--pop-muted);
  }
  .ico.on {
    color: var(--led, var(--danger));
  }
  :global(.poster-menu-item--danger) .ico {
    color: inherit;
  }
  @keyframes menu-in {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.98);
    }
  }
  :global([data-motion='reduced']) .menu:popover-open {
    animation: none;
  }
</style>
