<script lang="ts">
  /**
   * Library in the Groove poster style: paper ground from the cover-art palette, a masthead
   * (brand label, serif section title with an italic second line, the count as a tracked label,
   * an accent block + disc as the only parallax layers), poster tabs (tracked labels, underline
   * and dot on the active one), then ONE scrolling content pane. The page itself never scrolls.
   * Shared poster buttons (.lbtn) are defined here for the sections below.
   */
  import {
    LIBRARY_SECTIONS,
    SECTION_LABELS,
    library,
    type LibrarySection,
  } from '../lib/stores/library.svelte';
  import { parallax } from '../lib/parallax';
  import { ui } from '../lib/stores/ui.svelte';
  import LikedSection from '../components/library/LikedSection.svelte';
  import PlaylistsSection from '../components/library/PlaylistsSection.svelte';
  import RecentSection from '../components/library/RecentSection.svelte';
  import RecentLoop from '../components/library/RecentLoop.svelte';

  const section = $derived(library.section);

  const counts = $derived<Record<LibrarySection, number>>({
    liked: library.liked.length,
    playlists: library.playlists.length,
    recent: library.recent.length,
  });

  // Serif display title per section: the section word, then an italic second line.
  const HEADINGS: Record<LibrarySection, { a: string; b: string }> = {
    liked: { a: 'Liked', b: 'songs you keep coming back to.' },
    playlists: { a: 'Playlists', b: 'your mixes, your way.' },
    recent: { a: 'Recent', b: 'played lately.' },
  };

  const sub = $derived.by(() => {
    switch (section) {
      case 'liked':
        return counts.liked === 0 ? 'No liked songs yet' : `${counts.liked} liked ${counts.liked === 1 ? 'song' : 'songs'}`;
      case 'playlists':
        return counts.playlists === 0
          ? 'No playlists yet'
          : `${counts.playlists} ${counts.playlists === 1 ? 'playlist' : 'playlists'}`;
      case 'recent':
        return counts.recent === 0 ? 'Nothing played yet' : `${counts.recent} recent ${counts.recent === 1 ? 'play' : 'plays'}`;
    }
  });

  const sectionNo = $derived(String(LIBRARY_SECTIONS.indexOf(section) + 1).padStart(2, '0'));

  let tablist: HTMLDivElement | undefined = $state();

  function onTabKey(e: KeyboardEvent, i: number) {
    let next = i;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') next = (i + 1) % LIBRARY_SECTIONS.length;
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') next = (i - 1 + LIBRARY_SECTIONS.length) % LIBRARY_SECTIONS.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = LIBRARY_SECTIONS.length - 1;
    else return;
    e.preventDefault();
    const target = LIBRARY_SECTIONS[next]!;
    library.setSection(target);
    queueMicrotask(() => tablist?.querySelector<HTMLElement>(`#lib-tab-${target}`)?.focus());
  }
</script>

<div class="library paper grain">
  <div class="frame">
    <header class="mast" use:parallax={{ strength: ui.reducedMotion || !ui.parallax ? 0 : 12 }}>
      <div class="meta">
        <span class="poster-label brand"><span class="pixel">Groove<span class="slash">/</span>33</span> · Library</span>
        <span class="poster-label count">No. {sectionNo} · {sub}</span>
      </div>
      <span class="poster-rule" aria-hidden="true"></span>
      <div class="title-row">
        {#key section}
          <h1 class="display">
            <span class="roman">{HEADINGS[section].a}<span class="dot">.</span></span>
            <span class="italic">{HEADINGS[section].b}</span>
          </h1>
        {/key}
        <span class="deco" aria-hidden="true">
          <span class="block" data-depth="0.22"><span class="block-mark pixel">33</span></span>
          <span class="disc" data-depth="0.45"></span>
        </span>
      </div>
    </header>

    <div class="tabs" role="tablist" aria-label="Library sections" bind:this={tablist}>
      {#each LIBRARY_SECTIONS as s, i (s)}
        <button
          id="lib-tab-{s}"
          class="tab"
          class:active={section === s}
          role="tab"
          aria-selected={section === s}
          tabindex={section === s ? 0 : -1}
          onclick={() => library.setSection(s)}
          onkeydown={(e) => onTabKey(e, i)}
        >
          <span class="tab-no" aria-hidden="true">{String(i + 1).padStart(2, '0')}</span>
          <span class="tab-label">{SECTION_LABELS[s]}</span>
          {#if counts[s] > 0}<span class="tab-count">{counts[s]}</span>{/if}
        </button>
      {/each}
    </div>

    {#if section === 'recent'}<RecentLoop />{/if}

    <div class="content" tabindex="-1">
      {#key section}
        <div class="section-wrap">
          {#if section === 'liked'}
            <LikedSection />
          {:else if section === 'playlists'}
            <PlaylistsSection />
          {:else}
            <RecentSection />
          {/if}
        </div>
      {/key}
    </div>
  </div>
</div>

<style>
  .library {
    /* Local ink set from the cover-art palette; children read the remapped theme vars. */
    --l-ink: var(--art-ink);
    --l-paper: var(--art-paper);
    --l-accent: var(--art-accent);
    --l-muted: color-mix(in oklab, var(--art-ink) 72%, transparent);
    --l-line: color-mix(in oklab, var(--art-ink) 14%, transparent);
    --l-line-strong: color-mix(in oklab, var(--art-ink) 34%, transparent);
    --l-hover: color-mix(in oklab, var(--art-ink) 6%, transparent);
    --l-sheet: color-mix(in oklab, var(--art-paper) 86%, #fff);
    --l-queue: #a8741f;
    --gut: clamp(16px, 3.4vw, 48px);
    --fg: var(--l-ink);
    --fg-muted: var(--l-muted);
    --bg: var(--l-paper);
    --line: var(--l-line);
    --line-strong: var(--l-line-strong);
    --pill-line: var(--l-line-strong);
    --pill-solid-bg: var(--l-ink);
    --pill-solid-fg: var(--l-paper);
    --surface: color-mix(in oklab, var(--art-ink) 3%, transparent);
    --surface-hover: var(--l-hover);
    --pc-bg: var(--l-accent);
    position: relative;
    box-sizing: border-box;
    height: 100%;
    overflow: hidden;
    overscroll-behavior: none;
    /* Clear of SideNav: the rail (wide) or the Menu pill row (narrow); the paper runs under both. */
    padding: var(--nav-top, 0px) 0 0 var(--rail-w, 0px);
    container-type: inline-size;
  }
  :global([data-theme='dark']) .library {
    --l-sheet: color-mix(in oklab, var(--art-paper) 90%, #fff);
    --l-line: color-mix(in oklab, var(--art-ink) 16%, transparent);
  }
  .frame {
    position: relative;
    z-index: 2;
    height: 100%;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  /* ---------- masthead ---------- */
  .mast {
    flex: none;
    display: grid;
    gap: var(--space-2);
    padding: clamp(14px, 3.4vh, 40px) var(--gut) clamp(8px, 1.6vh, 16px);
    min-width: 0;
  }
  .meta {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
    min-width: 0;
  }
  .meta .poster-label {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .brand .pixel {
    letter-spacing: 0.06em;
  }
  .slash {
    color: var(--l-accent);
    margin: 0 1px;
  }
  .title-row {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--space-4);
    min-width: 0;
  }
  .display {
    margin: var(--space-1) 0 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: clamp(44px, min(9cqi, 11vh), 112px);
    line-height: 0.9;
    letter-spacing: -0.02em;
    animation: title-in var(--dur-3) var(--ease-out) both;
  }
  .italic {
    font-style: italic;
    font-size: 0.42em;
    line-height: 1.1;
    color: var(--l-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dot {
    color: var(--l-accent);
  }
  :global([data-theme='dark']) .dot,
  :global([data-theme='dark']) .slash {
    color: color-mix(in oklab, var(--art-accent) 60%, var(--art-ink));
  }
  .deco {
    --d: clamp(40px, min(7cqi, 10vh), 96px);
    position: relative;
    flex: none;
    width: calc(var(--d) * 1.5);
    height: var(--d);
    margin-bottom: 0.4em;
    pointer-events: none;
  }
  .block {
    position: absolute;
    inset: 0 calc(var(--d) * 0.42) 0 0;
    background: var(--l-accent);
    transition: background-color var(--poster-fade);
  }
  .block-mark {
    position: absolute;
    left: 6px;
    bottom: 2px;
    font-size: 11px;
    color: color-mix(in oklab, var(--art-accent) 35%, #fff);
  }
  .disc {
    position: absolute;
    right: 0;
    top: calc(var(--d) * -0.14);
    width: calc(var(--d) * 0.72);
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--art-accent2);
    transition: background-color var(--poster-fade);
  }

  /* ---------- poster tabs: tracked labels, underline + dot on the active one ---------- */
  .tabs {
    flex: none;
    display: flex;
    gap: clamp(14px, 3cqi, 32px);
    margin: 0 var(--gut);
    /* An inset hairline, so the active underline can sit on it inside the scroll box. */
    box-shadow: inset 0 -1px 0 var(--l-line-strong);
    overflow-x: auto;
    scrollbar-width: none;
  }
  .tab {
    position: relative;
    flex: none;
    display: inline-flex;
    align-items: baseline;
    gap: 7px;
    min-height: 40px;
    padding: 12px 2px 10px;
    font-size: var(--text-2xs);
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: var(--l-muted);
    transition: color var(--dur-2) var(--ease-out);
  }
  .tab::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--l-ink);
    transform: scaleX(0);
    transform-origin: 0 50%;
    transition: transform var(--dur-3) var(--ease-out);
  }
  .tab:hover {
    color: var(--l-ink);
  }
  .tab.active {
    color: var(--l-ink);
  }
  .tab.active::after {
    transform: none;
  }
  .tab-no {
    font-variant-numeric: tabular-nums;
    opacity: 0.6;
  }
  .tab.active .tab-no {
    opacity: 1;
  }
  /* The active tab's dot sits before its label. */
  .tab.active .tab-label::before {
    content: '';
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-right: 7px;
    border-radius: 50%;
    background: var(--l-accent);
    vertical-align: 1px;
  }
  .tab-count {
    font-variant-numeric: tabular-nums;
    font-weight: 500;
    opacity: 0.7;
  }
  .tab:focus-visible {
    border-radius: 0;
  }

  /* ---------- the one scrolling pane ---------- */
  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    overscroll-behavior: contain;
    padding: clamp(14px, 2.6vh, 26px) var(--gut) clamp(24px, 5vh, 56px);
    scrollbar-gutter: stable;
  }
  .section-wrap {
    animation: section-in var(--dur-3) var(--ease-out) both;
  }
  @keyframes section-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  @keyframes title-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  :global([data-motion='reduced']) .section-wrap,
  :global([data-motion='reduced']) .display {
    animation: none;
  }
  :global([data-motion='reduced']) .tab::after {
    transition: none;
  }

  /* ---------- shared poster buttons for the sections (.lbtn) ---------- */
  .library :global(.lbtn) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    flex: none;
    min-height: 36px;
    padding: 0 14px;
    border: 1px solid var(--l-line-strong);
    border-radius: 0;
    background: transparent;
    color: var(--l-ink);
    font-size: var(--text-2xs);
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    white-space: nowrap;
    transition:
      background-color var(--dur-2) var(--ease-out),
      border-color var(--dur-2) var(--ease-out),
      color var(--dur-2) var(--ease-out),
      transform var(--dur-1) var(--ease-out);
  }
  .library :global(.lbtn:hover:not(:disabled)) {
    border-color: var(--l-ink);
    background: var(--l-hover);
  }
  .library :global(.lbtn:active:not(:disabled)) {
    transform: translateY(1px);
  }
  .library :global(.lbtn:disabled) {
    opacity: 0.4;
  }
  .library :global(.lbtn:focus-visible) {
    border-radius: 0;
  }
  .library :global(.lbtn.solid) {
    border-color: var(--l-ink);
    background: var(--l-ink);
    color: var(--l-paper);
  }
  .library :global(.lbtn.solid:hover:not(:disabled)) {
    background: color-mix(in oklab, var(--l-ink) 86%, var(--l-accent));
  }
  .library :global(.lbtn.on) {
    border-color: var(--l-ink);
  }
  .library :global(.lbtn.danger) {
    border-color: var(--danger);
    background: var(--danger);
    color: #fff;
  }
  .library :global(.lbtn.danger:hover:not(:disabled)) {
    background: color-mix(in oklab, var(--danger) 86%, #000);
  }
  .library :global(.lbtn.ghost-danger:hover:not(:disabled)) {
    border-color: var(--danger);
    color: var(--danger);
    background: transparent;
  }

  /* ---------- responsive ---------- */
  @container (max-width: 639.98px) {
    .deco {
      --d: 44px;
    }
  }
  @container (max-width: 460px) {
    .meta .count {
      display: none;
    }
    .tab-no {
      display: none;
    }
    .italic {
      white-space: normal;
    }
  }
  /* Short windows: one slim title line so the list keeps its room. */
  @media (max-height: 640px) {
    .mast {
      padding-top: 10px;
      gap: 6px;
    }
    .display {
      flex-direction: row;
      align-items: baseline;
      gap: 12px;
      font-size: 34px;
    }
    .italic {
      font-size: 17px;
    }
    .deco {
      --d: 26px;
      margin-bottom: 4px;
    }
    .block-mark {
      display: none;
    }
    .tab {
      min-height: 34px;
      padding: 9px 2px 8px;
    }
  }
  @media (max-height: 640px) and (max-width: 520px) {
    .italic {
      display: none;
    }
  }
</style>
