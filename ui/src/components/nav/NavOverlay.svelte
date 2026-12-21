<script lang="ts">
  /**
   * The full-height editorial menu opened from SideNav (button or M). A modal <dialog>: the page
   * behind is inert, Tab wraps inside the sheet, Esc / M / a click on the dimmed area closes,
   * 1-4 pick a page.
   * Motion (`mode`, picked when the menu opens):
   *  - 'liquid' (>= 900px): the sheet is revealed by a wobbly blob clip-path that grows out of
   *    the rail's menu button (maths in liquid.ts, one rAF loop) and flows back into it on close;
   *    the names rise once the front has covered 40% of its radius.
   *  - 'slide' (narrow): the sheet slides in, names rise out of their masks one after another,
   *    one quick fade to close.
   *  - 'fade' (ui.reducedMotion): a plain quick fade.
   */
  import { tick, untrack } from 'svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import { cleanTitle } from '../../lib/format';
  import { miniHost } from '../../lib/mini/host.svelte';
  import { player } from '../../lib/stores/player.svelte';
  import { shortcutsHelp } from '../../lib/stores/shortcuts-help.svelte';
  import { ui, type Page } from '../../lib/stores/ui.svelte';
  import { NAV_ITEMS, navItem } from './nav-items';
  import { LIQUID, blobPath, droplets, liquidOrigin, makeGeometry, timeToShare, type BlobGeometry } from './liquid';

  const CLOSE_MS = 180;
  const FADE_MS = 140;

  let dialog: HTMLDialogElement | undefined = $state();
  let sheet: HTMLDivElement | undefined = $state();
  let scrim: HTMLButtonElement | undefined = $state();
  let goo: SVGSVGElement | undefined = $state();
  // $state so `bind:this={drops[i]}` is a reactive binding (silences binding_property_non_reactive).
  const drops: (SVGCircleElement | undefined)[] = $state([]);
  const stubs: (SVGCircleElement | undefined)[] = $state([]);
  let phase = $state<'closed' | 'open' | 'closing'>('closed');
  let mode = $state<'slide' | 'liquid' | 'fade'>('slide');
  /** Content motion: 'in' runs the staggered rise, 'wait' hides it until the liquid reaches it. */
  let content = $state<'idle' | 'wait' | 'in' | 'out' | 'back' | 'static'>('idle');
  let closeTimer: ReturnType<typeof setTimeout> | undefined;

  // Liquid state: read layout once per open/close, then only write clip-path per frame.
  let geom: BlobGeometry | null = null;
  let revealT = 0.45;
  let progress = 0;
  let dir: 1 | -1 = 1;
  let raf = 0;
  let last = 0;
  let closeStart = 0;

  const track = $derived(player.track);
  const playing = $derived(player.status === 'playing');
  const current = $derived(navItem(ui.page));
  const dark = $derived(ui.theme === 'dark');

  $effect(() => {
    const want = ui.navOpen;
    if (!dialog) return;
    untrack(() => (want ? show() : hide(false)));
  });

  function show() {
    if (!dialog) return;
    clearTimeout(closeTimer);
    if (dialog.open) {
      // Reopened while closing: the liquid turns round from where it is.
      if (phase === 'closing' && mode === 'liquid' && geom) {
        phase = 'open';
        dir = 1;
        content = progress >= revealT ? 'back' : 'wait';
        startLoop();
      } else {
        phase = 'open';
        if (mode === 'slide') content = 'in';
      }
      return;
    }
    // The menu animates even when the system asks for reduced motion (the user chose this;
    // the dialog is marked data-motion-free so global.css leaves its animation alone).
    mode = matchMedia('(min-width: 900px)').matches ? 'liquid' : 'slide';
    phase = 'open';
    content = mode === 'liquid' ? 'wait' : mode === 'slide' ? 'in' : 'static';
    dialog.showModal();
    if (mode === 'liquid') {
      // Same task as showModal, so the first painted frame is already clipped to a dot.
      measure();
      progress = 0;
      dir = 1;
      applyFrame(0);
      startLoop();
    }
    void tick().then(() => {
      const target =
        sheet?.querySelector<HTMLElement>('.item[aria-current="page"]') ?? sheet?.querySelector<HTMLElement>('.item');
      target?.focus({ preventScroll: true });
    });
  }

  function hide(immediate: boolean) {
    clearTimeout(closeTimer);
    if (!dialog?.open) {
      stopLiquid();
      phase = 'closed';
      return;
    }
    phase = 'closing';
    if (immediate) return finish();
    if (mode === 'liquid') {
      dir = -1;
      closeStart = performance.now();
      content = 'out';
      if (!raf) {
        // Fully open (clip removed): measure again in case the window changed, start covered.
        measure();
        progress = 1;
        applyFrame(1);
        startLoop();
      }
      return;
    }
    if (mode === 'slide') content = 'idle';
    closeTimer = setTimeout(finish, mode === 'fade' ? FADE_MS : CLOSE_MS);
  }

  /** Layout reads, once per open / cold close: sheet box and the visible menu button. */
  function measure() {
    if (!sheet) return;
    const box = sheet.getBoundingClientRect();
    let button: DOMRect | undefined;
    for (const t of document.querySelectorAll<HTMLElement>('[data-nav-toggle]')) {
      const r = t.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        button = r;
        break;
      }
    }
    const o = liquidOrigin(button, box);
    geom = makeGeometry({ originX: o.x, originY: o.y, width: box.width, height: box.height, seed: 33 });
    revealT = timeToShare(LIQUID.revealAt, geom);
    if (goo) {
      goo.style.left = `${box.left}px`;
      goo.style.top = `${box.top}px`;
      goo.setAttribute('width', String(Math.ceil(box.width)));
      goo.setAttribute('height', String(Math.ceil(box.height)));
    }
    sheet.style.willChange = 'clip-path';
  }

  function applyFrame(t: number) {
    if (!geom || !sheet) return;
    sheet.style.clipPath = `path('${blobPath(geom, t)}')`;
    if (scrim) scrim.style.opacity = String(Math.min(1, t / 0.45));
    const ds = droplets(geom, t);
    ds.forEach((d, i) => {
      const c = drops[i];
      const s = stubs[i];
      if (c) {
        c.setAttribute('cx', d.x.toFixed(1));
        c.setAttribute('cy', d.y.toFixed(1));
        c.setAttribute('r', d.r.toFixed(1));
      }
      if (s) {
        s.setAttribute('cx', d.sx.toFixed(1));
        s.setAttribute('cy', d.sy.toFixed(1));
        s.setAttribute('r', d.sr.toFixed(1));
      }
    });
  }

  function startLoop() {
    if (raf) return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  }

  function frame(now: number) {
    const dt = Math.min(64, Math.max(0, now - last));
    last = now;
    if (dir > 0) {
      progress = Math.min(1, progress + dt / LIQUID.openMs);
    } else {
      // The retract starts from rest: speed ramps in quadratically.
      const ramp = Math.min(1, (now - closeStart) / LIQUID.closeRampMs);
      progress = Math.max(0, progress - (dt / LIQUID.closeMs) * ramp * ramp);
    }
    applyFrame(progress);
    if (dir > 0 && content === 'wait' && progress >= revealT) content = 'in';
    if (dir > 0 && progress >= 1) {
      raf = 0;
      clearLiquid();
      return;
    }
    if (dir < 0 && progress <= 0) {
      raf = 0;
      finish();
      return;
    }
    raf = requestAnimationFrame(frame);
  }

  /** At t = 1 the blob covers everything, so dropping the clip changes no pixel. */
  function clearLiquid() {
    if (sheet) {
      sheet.style.clipPath = '';
      sheet.style.willChange = '';
    }
    if (scrim) scrim.style.opacity = '';
    for (const c of [...drops, ...stubs]) c?.setAttribute('r', '0');
  }

  function stopLiquid() {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
    progress = 0;
    clearLiquid();
  }

  function finish() {
    stopLiquid();
    if (dialog?.open) dialog.close();
    phase = 'closed';
    content = 'idle';
    // The dialog hands focus back to what had it; if that left with the old page, use the toggle.
    const active = document.activeElement;
    if (!active || active === document.body || !(active as HTMLElement).isConnected) {
      const toggles = document.querySelectorAll<HTMLElement>('[data-nav-toggle]');
      for (const t of toggles) {
        if (t.getClientRects().length > 0) {
          t.focus({ preventScroll: true });
          break;
        }
      }
    }
  }

  function close() {
    ui.closeNav();
  }

  function pick(page: Page) {
    if (page !== ui.page) ui.go(page);
    close();
  }

  function openShortcuts() {
    // Leave at once so the shortcuts dialog gets the keyboard, then show it.
    ui.closeNav();
    hide(true);
    shortcutsHelp.show();
  }

  function onCancel(e: Event) {
    // Esc: run the animated close instead of the instant native one.
    e.preventDefault();
    close();
  }

  function onClose() {
    // Closed some other way (e.g. a second Esc during the fade): keep the store in step.
    clearTimeout(closeTimer);
    stopLiquid();
    phase = 'closed';
    content = 'idle';
    if (ui.navOpen) ui.closeNav();
  }

  function focusables(): HTMLElement[] {
    if (!sheet) return [];
    return [...sheet.querySelectorAll<HTMLElement>('button:not([disabled]), [href], [tabindex]:not([tabindex="-1"])')].filter(
      (el) => el.getClientRects().length > 0,
    );
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === 'Tab') {
      const list = focusables();
      if (list.length === 0) return;
      const first = list[0]!;
      const last = list[list.length - 1]!;
      const active = document.activeElement;
      if (e.shiftKey && (active === first || !sheet?.contains(active))) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && (active === last || !sheet?.contains(active))) {
        e.preventDefault();
        first.focus();
      }
      return;
    }
    if ((e.key === 'm' || e.key === 'M') && !e.shiftKey) {
      e.preventDefault();
      close();
      return;
    }
    const item = NAV_ITEMS.find((i) => i.key === e.key);
    if (item) {
      e.preventDefault();
      pick(item.page);
    }
  }
</script>

<dialog
  bind:this={dialog}
  id="side-nav-menu"
  class="menu"
  data-phase={phase}
  data-mode={mode}
  data-content={content}
  data-motion-free
  aria-label="Menu"
  oncancel={onCancel}
  onclose={onClose}
  onkeydown={onKeyDown}
>
  <button type="button" class="scrim" tabindex="-1" aria-label="Close menu" bind:this={scrim} onclick={close}></button>

  <!-- Liquid mode only: droplets that run ahead of the blob and merge back. Gooey, never on text. -->
  <svg class="goo" bind:this={goo} aria-hidden="true" focusable="false">
    <defs>
      <filter id="nav-goo" x="-100%" y="-100%" width="300%" height="300%" color-interpolation-filters="sRGB">
        <feGaussianBlur in="SourceGraphic" stdDeviation="7" result="blur" />
        <feColorMatrix in="blur" type="matrix" values="1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 20 -9" result="goo" />
        <feComposite in="SourceGraphic" in2="goo" operator="atop" />
      </filter>
    </defs>
    {#each [0, 1, 2] as i (i)}
      <g filter="url(#nav-goo)">
        <circle bind:this={stubs[i]} r="0" />
        <circle bind:this={drops[i]} r="0" />
      </g>
    {/each}
  </svg>

  <div class="sheet grain" bind:this={sheet}>
    <button type="button" class="close" title="Close (Esc)" onclick={close}>
      <Icon name="close" size={18} />
      <span class="close-word">Close</span>
    </button>

    <div class="spine" aria-hidden="true">
      <span class="spine-mark pixel">Index</span>
    </div>

    <div class="body">
      <header class="head">
        <span class="poster-label brand"><span class="pixel">Groove<span class="slash">/</span>33</span> — Index</span>
        <span class="poster-label">No. {current.no} / 04</span>
      </header>

      <nav class="index" aria-label="Pages">
        <ol>
          {#each NAV_ITEMS as item, i (item.page)}
            {@const here = item.page === ui.page}
            <li style:--i={i}>
              <button
                type="button"
                class="item"
                aria-current={here ? 'page' : undefined}
                aria-keyshortcuts={item.key}
                onclick={() => pick(item.page)}
              >
                <span class="no">{item.no}</span>
                <span class="name-mask"><span class="name">{item.label}<span class="line" aria-hidden="true"></span></span></span>
                <span class="meta">
                  {#if here}<span class="poster-label here"><i aria-hidden="true"></i>You are here</span>{/if}
                  <span class="poster-label hint">{item.hint}</span>
                </span>
              </button>
            </li>
          {/each}
        </ol>
      </nav>

      <section class="deck" aria-label="Now playing">
        <span class="poster-label deck-label">On the deck</span>
        {#if track}
          <div class="np">
            <button type="button" class="np-cover" title="Open Now playing" onclick={() => pick('now')}>
              <Cover url={track.cover_url} cssPx={112} alt="">
                <span class="np-ph" aria-hidden="true"><Icon name="disc" size={28} /></span>
              </Cover>
              <span class="sr-only">Open Now playing</span>
            </button>
            <div class="np-text">
              <span class="np-title">{cleanTitle(track.title)}</span>
              <span class="np-artist">{track.artists || 'Unknown artist'}</span>
            </div>
            <button
              type="button"
              class="np-play"
              aria-label={playing ? 'Pause' : 'Play'}
              title={playing ? 'Pause (Space)' : 'Play (Space)'}
              onclick={() => void player.togglePlay()}
            >
              <Icon name={playing ? 'pause' : 'play'} size={18} />
            </button>
          </div>
        {:else}
          <p class="np-empty">
            <span class="np-title">Nothing on the deck.</span>
            <span class="np-artist">Search from Home to drop the needle.</span>
          </p>
        {/if}
      </section>

      <footer class="foot">
        <div class="tools">
          <button type="button" class="tool" aria-pressed={miniHost.open} onclick={() => miniHost.toggle()}>
            <Icon name="miniPlayer" size={16} />
            <span>Mini player</span>
            <span class="state">{miniHost.open ? 'On' : 'Off'}</span>
          </button>
          <button type="button" class="tool" aria-keyshortcuts="T" onclick={() => ui.toggleTheme()}>
            <Icon name={dark ? 'moon' : 'sun'} size={16} />
            <span>Theme</span>
            <span class="state">{dark ? 'Dark' : 'Light'}</span>
          </button>
          <button type="button" class="tool" aria-keyshortcuts="?" onclick={openShortcuts}>
            <Icon name="keyboard" size={16} />
            <span>Shortcuts</span>
            <kbd class="state">?</kbd>
          </button>
        </div>
        <span class="poster-label keys" aria-hidden="true">1–4 jump · M or Esc closes</span>
      </footer>
    </div>
  </div>
</dialog>

<style>
  /* ---------- the dialog: a transparent full-viewport layer ---------- */
  .menu {
    --ink: var(--art-ink);
    --paper: var(--art-paper);
    --accent: var(--art-accent);
    --muted: color-mix(in oklab, var(--art-ink) 62%, transparent);
    --line: color-mix(in oklab, var(--art-ink) 14%, transparent);
    --line-strong: color-mix(in oklab, var(--art-ink) 34%, transparent);
    --hover: color-mix(in oklab, var(--art-ink) 7%, transparent);
    --ease-ui: cubic-bezier(0.2, 0.8, 0.2, 1);
    --ease-enter: cubic-bezier(0.22, 1, 0.36, 1);
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: var(--ink);
    overflow: hidden;
  }
  .menu::backdrop {
    background: transparent;
  }

  .scrim {
    position: absolute;
    inset: 0;
    width: 100%;
    border-radius: 0;
    background: color-mix(in oklab, var(--art-ink) 42%, transparent);
    cursor: default;
  }

  /* ---------- the sheet ---------- */
  .sheet {
    position: absolute;
    inset: 0 auto 0 0;
    width: min(100%, max(760px, 70vw));
    max-width: 1240px;
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr);
    background-color: var(--paper);
    border-right: 1px solid var(--line-strong);
    box-shadow: 40px 0 120px -60px rgba(0, 0, 0, 0.6);
    overflow: hidden;
    container-type: inline-size;
  }
  .spine {
    display: grid;
    place-items: center;
    border-right: 1px solid var(--line);
  }
  .spine-mark {
    writing-mode: vertical-rl;
    rotate: 180deg;
    font-size: 12px;
    letter-spacing: 0.3em;
    color: var(--muted);
  }
  /* Sits exactly where the rail's menu button is. */
  .close {
    position: absolute;
    z-index: 2;
    top: 12px;
    left: 12px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    width: 40px;
    height: 40px;
    border: 1px solid var(--line-strong);
    color: inherit;
    transition: background-color var(--dur-1) var(--ease-ui);
  }
  .close-word {
    display: none;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.18em;
    text-transform: uppercase;
  }

  .body {
    --gut: clamp(24px, 4.5vw, 72px);
    min-width: 0;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(220px, 1fr);
    grid-template-rows: auto minmax(0, 1fr) auto;
    grid-template-areas:
      'head  head'
      'index deck'
      'foot  foot';
    column-gap: clamp(28px, 4vw, 64px);
    padding: 0 var(--gut);
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .head {
    grid-area: head;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    height: 64px;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
  }
  .brand .pixel {
    font-size: 12px;
    letter-spacing: 0.1em;
    color: var(--ink);
  }
  .slash {
    opacity: 0.35;
    margin: 0 2px;
  }

  /* ---------- the index ---------- */
  .index {
    grid-area: index;
    align-self: center;
    padding: clamp(20px, 5vh, 56px) 0;
  }
  .index ol {
    margin: 0;
    padding: 0;
    list-style: none;
    border-bottom: 1px solid var(--line);
  }
  .item {
    width: 100%;
    display: grid;
    /* The caption sits UNDER the name, never beside it, so a long name can't run into it. */
    grid-template-columns: 4ch minmax(0, 1fr);
    grid-template-areas:
      'no name'
      '.  meta';
    align-items: center;
    column-gap: clamp(12px, 2vw, 28px);
    padding: clamp(6px, 1.4vh, 14px) 0;
    border-top: 1px solid var(--line);
    border-radius: 0;
    color: inherit;
    text-align: left;
  }
  .no {
    grid-area: no;
    align-self: start;
    padding-top: 0.9em;
    font-size: 12px;
    font-weight: 500;
    letter-spacing: 0.14em;
    font-variant-numeric: tabular-nums;
    color: var(--muted);
    transition: color var(--dur-1) var(--ease-ui);
  }
  .name-mask {
    grid-area: name;
    display: block;
    min-width: 0;
    /* Room for descenders, the underline and italic overhang. */
    padding-bottom: 0.08em;
    padding-right: 0.25em;
  }
  .name {
    position: relative;
    display: inline-block;
    font-family: var(--font-serif);
    font-weight: 400;
    /* Sized from the sheet so the longest name (italic 'Now playing', about 5.3em wide) fits its
       column: the list column is roughly 0.6 * (sheet - 190px) minus the number column. */
    font-size: clamp(34px, 6.2cqi, 92px);
    line-height: 1;
    letter-spacing: -0.02em;
    white-space: nowrap;
    overflow: visible;
    min-width: 0;
    transition: translate 240ms var(--ease-ui);
  }
  .line {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0.04em;
    height: 1px;
    background: currentColor;
    transform: scaleX(0);
    transform-origin: right;
    transition: transform 240ms var(--ease-ui);
  }
  .meta {
    grid-area: meta;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 16px;
    min-width: 0;
    text-align: left;
  }
  .hint {
    color: var(--muted);
  }
  .here {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    color: var(--accent);
  }
  .here i {
    width: 6px;
    height: 6px;
    background: currentColor;
  }

  /* Current page: italic name, accent number, a 2px rule under it. */
  .item[aria-current='page'] .name {
    font-style: italic;
  }
  .item[aria-current='page'] .no {
    color: var(--accent);
  }
  .item[aria-current='page'] .line {
    height: 2px;
    transform: none;
  }

  /* Hover (fine pointer) and keyboard focus: the name slides and an underline draws in. */
  @media (hover: hover) and (pointer: fine) {
    .item:hover .name {
      translate: 14px 0;
    }
    .item:hover .line {
      transform: scaleX(1);
      transform-origin: left;
    }
    .item:hover .no {
      color: var(--ink);
    }
    .close:hover,
    .tool:hover,
    .np-cover:hover {
      background-color: var(--hover);
    }
    .np-play:hover {
      background-color: color-mix(in oklab, var(--ink) 86%, var(--paper));
    }
  }
  .item:focus-visible {
    outline-offset: -2px;
  }
  .item:focus-visible .name {
    translate: 14px 0;
  }
  .item:focus-visible .line {
    transform: scaleX(1);
    transform-origin: left;
  }

  /* ---------- now playing ---------- */
  .deck {
    grid-area: deck;
    align-self: center;
    display: grid;
    gap: 14px;
    padding: 20px 0;
    border-top: 1px solid var(--line-strong);
  }
  .deck-label {
    color: var(--muted);
  }
  .np {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas:
      'cover cover'
      'text  play';
    align-items: center;
    gap: 14px;
  }
  .np-cover {
    grid-area: cover;
    justify-self: start;
    position: relative;
    width: 112px;
    height: 112px;
    padding: 0;
    border-radius: 0;
    overflow: hidden;
    border: 1px solid var(--line-strong);
    background: var(--hover);
  }
  .np-ph {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    color: var(--muted);
  }
  .np-text {
    grid-area: text;
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .np-title {
    font-family: var(--font-serif);
    font-size: 24px;
    line-height: 1.05;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .np-artist {
    font-size: 13px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .np-play {
    grid-area: play;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    background: var(--ink);
    color: var(--paper);
    transition: background-color var(--dur-1) var(--ease-ui);
  }
  .np-play:focus-visible {
    border-radius: 50%;
  }
  .np-play:active,
  .tool:active {
    scale: 0.985;
  }
  .np-empty {
    display: grid;
    gap: 6px;
    margin: 0;
  }

  /* ---------- bottom row ---------- */
  .foot {
    grid-area: foot;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 12px var(--space-4);
    padding: 14px 0 18px;
    border-top: 1px solid var(--line);
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .tool {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    height: 38px;
    padding: 0 14px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-pill);
    color: inherit;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    transition: background-color var(--dur-1) var(--ease-ui);
  }
  .tool:focus-visible {
    border-radius: var(--radius-pill);
  }
  .state {
    padding-left: 9px;
    border-left: 1px solid var(--line-strong);
    font-family: inherit;
    font-size: inherit;
    color: var(--muted);
  }
  .tool[aria-pressed='true'] .state {
    color: var(--accent);
  }
  .keys {
    color: var(--muted);
  }

  /* ---------- narrow: the sheet takes the window ---------- */
  @media (max-width: 899.98px) {
    .sheet {
      width: 100%;
      grid-template-columns: minmax(0, 1fr);
      border-right: 0;
    }
    .spine {
      display: none;
    }
    /* Sits exactly where the narrow "Menu" pill is. */
    .close {
      top: 6px;
      left: 8px;
      width: auto;
      height: 36px;
      padding: 0 14px 0 11px;
      border-radius: var(--radius-pill);
    }
    .close:focus-visible {
      border-radius: var(--radius-pill);
    }
    .close-word {
      display: inline;
    }
    .body {
      --gut: clamp(16px, 5vw, 32px);
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto auto auto auto;
      grid-template-areas:
        'head'
        'index'
        'deck'
        'foot';
      align-content: start;
    }
    .head {
      height: 48px;
      justify-content: flex-end;
    }
    .head .brand {
      display: none;
    }
    .index {
      align-self: start;
      padding: 16px 0 24px;
    }
    .name {
      /* Use container query for narrow screens too */
      font-size: clamp(38px, 9cqi, 72px);
    }
    .item {
      grid-template-columns: 3ch minmax(0, 1fr);
    }
    .meta {
      padding-bottom: 4px;
    }
    .deck {
      padding: 16px 0;
      border-top: 1px solid var(--line-strong);
    }
    .np {
      grid-template-columns: auto minmax(0, 1fr) auto;
      grid-template-areas: 'cover text play';
    }
    .np-cover {
      width: 64px;
      height: 64px;
    }
    .np-title {
      font-size: 20px;
    }
    .keys {
      display: none;
    }
  }

  /* ---------- container queries for responsive layout ---------- */
  @container (width < 900px) {
    .body {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto auto auto auto;
      grid-template-areas:
        'head'
        'index'
        'deck'
        'foot';
    }
    .deck {
      border-top: 1px solid var(--line-strong);
    }
  }

  /* Ensure name never clips in very narrow containers */
  @container (width < 500px) {
    .name {
      font-size: clamp(32px, 8cqi, 44px);
    }
  }

  /* ---------- motion ----------
     data-mode: 'slide' (narrow), 'liquid' (wide, clip-path driven from JS), 'fade' (reduced).
     data-content: 'in' runs the staggered rise (slide: at once; liquid: when the front is 40% out). */

  /* slide: the sheet slides in, one quick fade to close */
  .menu[data-mode='slide'][data-phase='open'] .scrim {
    animation: fade-in 320ms var(--ease-ui) both;
  }
  .menu[data-mode='slide'][data-phase='open'] .sheet {
    animation: sheet-in 460ms var(--ease-enter) both;
  }
  .menu[data-mode='slide'][data-phase='closing'] .scrim {
    animation: fade-out 180ms var(--ease-ui) both;
  }
  .menu[data-mode='slide'][data-phase='closing'] .sheet {
    animation: sheet-out 180ms var(--ease-ui) both;
  }

  /* fade: reduced motion */
  .menu[data-mode='fade'][data-phase='open'] .scrim,
  .menu[data-mode='fade'][data-phase='open'] .sheet {
    animation: fade-in 140ms linear both;
  }
  .menu[data-mode='fade'][data-phase='closing'] .scrim,
  .menu[data-mode='fade'][data-phase='closing'] .sheet {
    animation: fade-out 140ms linear both;
  }

  /* liquid: the blob clip and the scrim opacity are written per frame; content waits for it */
  .goo {
    display: none;
    position: absolute;
    left: 0;
    top: 0;
    overflow: hidden;
    pointer-events: none;
    fill: var(--paper);
  }
  .menu[data-mode='liquid'] .goo {
    display: block;
  }
  .menu[data-content='wait'] .body {
    opacity: 0;
  }
  .menu[data-content='out'] .body {
    animation: fade-out 140ms var(--ease-ui) both;
  }
  .menu[data-content='back'] .body {
    animation: fade-in 180ms var(--ease-ui) both;
  }

  /* the staggered content rise, shared by slide and liquid */
  .menu[data-content='in'] .name-mask {
    /* A mask for the rise without overflow: hidden; generous so no glyph is ever cut. */
    clip-path: inset(-0.6em -100vw -0.2em -2em);
  }
  .menu[data-content='in'] .name {
    animation: rise 680ms var(--ease-enter) both;
    animation-delay: calc(120ms + var(--i) * 70ms);
  }
  .menu[data-content='in'] .no,
  .menu[data-content='in'] .meta {
    animation: fade-up 520ms var(--ease-enter) both;
    animation-delay: calc(200ms + var(--i) * 70ms);
  }
  .menu[data-content='in'] .head,
  .menu[data-content='in'] .deck,
  .menu[data-content='in'] .foot {
    animation: fade-up 520ms var(--ease-enter) both;
  }
  .menu[data-content='in'] .head {
    animation-delay: 80ms;
  }
  .menu[data-content='in'] .deck {
    animation-delay: 420ms;
  }
  .menu[data-content='in'] .foot {
    animation-delay: 480ms;
  }

  @keyframes fade-in {
    from {
      opacity: 0;
    }
  }
  @keyframes fade-out {
    to {
      opacity: 0;
    }
  }
  @keyframes sheet-in {
    from {
      opacity: 0;
      transform: translateX(-28px);
    }
  }
  @keyframes sheet-out {
    to {
      opacity: 0;
      transform: translateX(-16px);
    }
  }
  @keyframes rise {
    from {
      transform: translateY(105%);
    }
  }
  @keyframes fade-up {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
  }

  :global([data-motion='reduced']) .menu .name,
  :global([data-motion='reduced']) .menu .line {
    transition: none;
  }
</style>
