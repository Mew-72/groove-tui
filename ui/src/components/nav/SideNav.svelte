<script lang="ts">
  /**
   * The app's one navigation, mounted once in App.svelte and shown on every page.
   *  - Wide (>= 900px): a 64px rail on the left (menu button, vertical GROOVE/33 mark, the
   *    current page's number). App.svelte publishes `--rail-w: 64px`, `--nav-top: 0px`.
   *  - Narrow (< 900px): no rail; a small "Menu" pill fixed top-left. `--rail-w: 0px`,
   *    `--nav-top: 48px` (pages keep that row clear).
   * Both open the same full-height menu (NavOverlay); M toggles it, 1-4 jump to a page.
   */
  import { ui } from '../../lib/stores/ui.svelte';
  import NavOverlay from './NavOverlay.svelte';
  import { navItem } from './nav-items';

  const current = $derived(navItem(ui.page));
</script>

<nav class="rail" aria-label="Main">
  <button
    type="button"
    class="toggle square"
    data-nav-toggle
    aria-haspopup="dialog"
    aria-expanded={ui.navOpen}
    aria-controls="side-nav-menu"
    aria-keyshortcuts="M"
    title="Menu (M)"
    onclick={() => ui.toggleNav()}
  >
    <span class="bars" aria-hidden="true"><i></i><i></i></span>
    <span class="sr-only">Menu</span>
  </button>

  <span class="mark pixel" aria-hidden="true">Groove<span class="slash">/</span>33</span>

  <span class="here" aria-hidden="true">
    <span class="here-name">{current.label}</span>
    <span class="here-no">{current.no}</span>
  </span>
</nav>

<div class="topbtn">
  <button
    type="button"
    class="toggle pill"
    data-nav-toggle
    aria-haspopup="dialog"
    aria-expanded={ui.navOpen}
    aria-controls="side-nav-menu"
    aria-keyshortcuts="M"
    title="Menu (M)"
    onclick={() => ui.toggleNav()}
  >
    <span class="bars" aria-hidden="true"><i></i><i></i></span>
    <span class="word">Menu</span>
    <span class="sr-only">, {current.label}</span>
  </button>
</div>

<NavOverlay />

<style>
  /* ---------- wide: the rail ---------- */
  .rail {
    position: fixed;
    z-index: 20;
    inset: 0 auto 0 0;
    width: 64px;
    box-sizing: border-box;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    justify-items: center;
    padding: 12px 0 18px;
    background-color: var(--art-paper);
    color: var(--art-ink);
    border-right: 1px solid color-mix(in oklab, var(--art-ink) 14%, transparent);
    transition:
      background-color var(--poster-fade),
      color var(--poster-fade),
      border-color var(--poster-fade);
  }
  .mark {
    align-self: center;
    writing-mode: vertical-rl;
    rotate: 180deg;
    font-size: 13px;
    letter-spacing: 0.18em;
    white-space: nowrap;
  }
  .slash {
    opacity: 0.35;
    margin: 4px 0;
  }
  .here {
    display: grid;
    justify-items: center;
    gap: 10px;
  }
  .here-name {
    writing-mode: vertical-rl;
    rotate: 180deg;
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0.22em;
    text-transform: uppercase;
    white-space: nowrap;
    color: color-mix(in oklab, var(--art-ink) 62%, transparent);
  }
  .here-no {
    padding-top: 10px;
    border-top: 1px solid color-mix(in oklab, var(--art-ink) 34%, transparent);
    font-family: var(--font-serif);
    font-size: 20px;
    font-variant-numeric: tabular-nums;
    line-height: 1;
  }

  /* ---------- the toggles ---------- */
  .toggle {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    color: var(--art-ink);
    transition:
      background-color var(--dur-1) var(--ease-out),
      border-color var(--dur-1) var(--ease-out);
  }
  .square {
    width: 40px;
    height: 40px;
    border: 1px solid color-mix(in oklab, var(--art-ink) 34%, transparent);
  }
  .bars {
    display: grid;
    gap: 5px;
    width: 18px;
  }
  .bars i {
    display: block;
    height: 1.5px;
    background: currentColor;
    transition: translate var(--dur-2) var(--ease-out);
  }
  .bars i:last-child {
    width: 12px;
  }
  @media (hover: hover) and (pointer: fine) {
    .toggle:hover {
      background-color: color-mix(in oklab, var(--art-ink) 8%, transparent);
    }
    .toggle:hover .bars i:last-child {
      translate: 6px 0;
    }
  }
  .toggle:active {
    background-color: color-mix(in oklab, var(--art-ink) 14%, transparent);
  }

  /* ---------- narrow: the top-left pill ---------- */
  .topbtn {
    display: none;
    position: fixed;
    z-index: 20;
    top: 6px;
    left: 8px;
  }
  .pill {
    height: 36px;
    padding: 0 14px 0 12px;
    border-radius: var(--radius-pill);
    border: 1px solid color-mix(in oklab, var(--art-ink) 34%, transparent);
    background-color: color-mix(in oklab, var(--art-paper) 88%, transparent);
    backdrop-filter: blur(8px);
  }
  .pill:focus-visible {
    border-radius: var(--radius-pill);
  }
  .word {
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.18em;
    text-transform: uppercase;
  }

  @media (max-width: 899.98px) {
    .rail {
      display: none;
    }
    .topbtn {
      display: block;
    }
  }
  :global([data-motion='reduced']) .bars i {
    transition: none;
  }
</style>
