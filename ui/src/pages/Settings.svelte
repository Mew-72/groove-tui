<script lang="ts" module>
  import type { SettingsSectionId } from '../components/settings/sections';
  // The open section survives leaving and reopening Settings within a session.
  let lastSection: SettingsSectionId = 'appearance';
</script>

<script lang="ts">
  /**
   * Settings: its own full page, outside the Home / Now / Library order. Opened from the side
   * menu, key 4 or a gear (`ui.openSettings()`); Back or Esc returns to the page it came from.
   * Wide: a section list beside the content. Narrow (container < 760px): section chips on top.
   */
  import { onMount, tick } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import AboutSettings from '../components/settings/AboutSettings.svelte';
  import AppearanceSettings from '../components/settings/AppearanceSettings.svelte';
  import CookiesSettings from '../components/settings/CookiesSettings.svelte';
  import LibrarySettings from '../components/settings/LibrarySettings.svelte';
  import PlaybackSettings from '../components/settings/PlaybackSettings.svelte';
  import ShortcutsSettings from '../components/settings/ShortcutsSettings.svelte';
  import { SETTINGS_SECTIONS, sectionNumber, stepSection } from '../components/settings/sections';
  import { artPalette } from '../lib/stores/palette.svelte';
  import { PAGE_LABELS, ui } from '../lib/stores/ui.svelte';

  let section = $state<SettingsSectionId>(lastSection);
  let tablist: HTMLElement | undefined = $state();
  let backBtn: HTMLButtonElement | undefined = $state();
  let scroller: HTMLDivElement | undefined = $state();

  const info = $derived(SETTINGS_SECTIONS.find((s) => s.id === section) ?? SETTINGS_SECTIONS[0]!);
  const backTo = $derived(PAGE_LABELS[ui.previousPage]);

  function select(id: SettingsSectionId) {
    section = lastSection = id;
    scroller?.scrollTo({ top: 0 });
  }

  function onTabKey(e: KeyboardEvent) {
    let next: SettingsSectionId;
    if (e.key === 'ArrowDown' || e.key === 'ArrowRight') next = stepSection(section, 1);
    else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') next = stepSection(section, -1);
    else if (e.key === 'Home') next = SETTINGS_SECTIONS[0]!.id;
    else if (e.key === 'End') next = SETTINGS_SECTIONS[SETTINGS_SECTIONS.length - 1]!.id;
    else return;
    // Consumed here so the app's seek / volume shortcuts don't also fire.
    e.preventDefault();
    select(next);
    void tick().then(() => tablist?.querySelector<HTMLElement>(`#settings-tab-${next}`)?.focus());
  }

  onMount(() => {
    // Land keyboard users on Back, the page's way out.
    backBtn?.focus({ preventScroll: true });
  });
</script>

<div class="settings paper grain" style={artPalette.style}>
  <div class="scroll" bind:this={scroller}>
    <header class="top">
      <button type="button" class="back" bind:this={backBtn} title="Back (Esc)" onclick={() => ui.closeSettings()}>
        <Icon name="arrowLeft" size={18} />
        <span>Back<span class="to"> to {backTo}</span></span>
      </button>
      <span class="logo">
        <span class="brand pixel" aria-label="Groove">Groove<span class="slash">/</span>33</span>
        <span class="here">Settings</span>
      </span>
    </header>

    <div class="masthead">
      <div class="meta">
        <span class="poster-label">Groove/33 · Preferences</span>
        <span class="poster-label">Saved on this computer</span>
      </div>
      <span class="poster-rule" aria-hidden="true"></span>
      <h1 class="display">Settings<span class="dot">.</span></h1>
    </div>

    <div class="body">
      <nav class="index" aria-label="Settings sections">
        <div
          class="tabs"
          role="tablist"
          aria-orientation="vertical"
          tabindex="-1"
          bind:this={tablist}
          onkeydown={onTabKey}
        >
          {#each SETTINGS_SECTIONS as s (s.id)}
            <button
              type="button"
              id="settings-tab-{s.id}"
              class="tab"
              role="tab"
              aria-selected={section === s.id}
              aria-controls="settings-panel"
              tabindex={section === s.id ? 0 : -1}
              onclick={() => select(s.id)}
            >
              <span class="no" aria-hidden="true">{sectionNumber(s.id)}</span>
              <span class="tab-label">{s.label}</span>
            </button>
          {/each}
        </div>
      </nav>

      <div class="panel" id="settings-panel" role="tabpanel" aria-labelledby="settings-tab-{section}">
        {#key section}
          {#if section === 'appearance'}
            <AppearanceSettings {info} />
          {:else if section === 'playback'}
            <PlaybackSettings {info} />
          {:else if section === 'library'}
            <LibrarySettings {info} />
          {:else if section === 'shortcuts'}
            <ShortcutsSettings {info} />
          {:else if section === 'cookies'}
            <CookiesSettings {info} />
          {:else}
            <AboutSettings {info} />
          {/if}
        {/key}
      </div>
    </div>
  </div>
</div>

<style>
  .settings {
    /* Local ink set, from the cover-art palette (or the house palette when that is off). */
    --s-ink: var(--art-ink);
    --s-paper: var(--art-paper);
    --s-accent: var(--art-accent);
    --s-muted: color-mix(in oklab, var(--art-ink) 72%, transparent);
    --s-line: color-mix(in oklab, var(--art-ink) 14%, transparent);
    --s-line-strong: color-mix(in oklab, var(--art-ink) 34%, transparent);
    --s-hover: color-mix(in oklab, var(--art-ink) 7%, transparent);
    --gut: clamp(16px, 3.4vw, 48px);
    position: absolute;
    inset: 0;
    /* Clear of SideNav: the rail (wide) or the Menu pill row (narrow); the paper runs under both. */
    padding: var(--nav-top, 0px) 0 0 var(--rail-w, 0px);
    box-sizing: border-box;
    container: settings / inline-size;
  }
  .scroll {
    position: relative;
    z-index: 2;
    height: 100%;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 0 var(--gut) var(--space-8);
  }

  /* ---------- header: same 60px bar as the other pages ---------- */
  .top {
    position: sticky;
    top: 0;
    z-index: 3;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    height: 60px;
    margin: 0 calc(-1 * var(--gut));
    padding: 0 var(--gut);
    background: var(--art-paper);
    border-bottom: 1px solid var(--s-line);
    transition: background-color var(--poster-fade);
  }
  .back {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    padding: 0 14px 0 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--s-line-strong);
    font-size: var(--text-sm);
    font-weight: 550;
    color: inherit;
    transition: background-color var(--dur-2) var(--ease-out);
  }
  .back:hover {
    background: var(--s-hover);
  }
  .back:focus-visible {
    border-radius: var(--radius-pill);
  }
  .logo {
    display: inline-flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
  }
  .brand {
    font-size: 15px;
    white-space: nowrap;
  }
  .slash {
    opacity: 0.35;
    margin: 0 2px;
  }
  .here {
    padding-left: 10px;
    border-left: 1px solid var(--s-line-strong);
    font-size: 13px;
    color: var(--s-muted);
    white-space: nowrap;
  }

  /* ---------- masthead ---------- */
  .masthead {
    display: grid;
    gap: var(--space-2);
    padding: clamp(20px, 4vh, 44px) 0 clamp(16px, 3vh, 32px);
  }
  .meta {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
  }
  .display {
    margin: var(--space-2) 0 0;
    font-family: var(--font-serif);
    font-size: clamp(48px, 9cqi, 112px);
    font-weight: 400;
    letter-spacing: -0.02em;
    line-height: 0.9;
  }
  .dot {
    color: var(--s-accent);
  }

  /* ---------- body: narrow first (chips on top) ---------- */
  .body {
    display: grid;
    gap: var(--space-5);
  }
  .index {
    position: sticky;
    top: 60px;
    z-index: 2;
    margin: 0 calc(-1 * var(--gut));
    padding: var(--space-2) var(--gut);
    background: var(--art-paper);
    transition: background-color var(--poster-fade);
  }
  .tabs {
    display: flex;
    gap: var(--space-2);
    overflow-x: auto;
    scrollbar-width: none;
  }
  .tab {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    flex: none;
    min-height: 36px;
    padding: 0 14px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--s-line-strong);
    font-size: var(--text-sm);
    font-weight: 500;
    color: inherit;
    line-height: 34px;
    transition:
      background-color var(--dur-2) var(--ease-out),
      color var(--dur-2) var(--ease-out);
  }
  .tab:hover {
    background: var(--s-hover);
  }
  .tab[aria-selected='true'] {
    background: var(--s-ink);
    border-color: var(--s-ink);
    color: var(--s-paper);
  }
  .tab:focus-visible {
    border-radius: var(--radius-pill);
  }
  .no {
    font-size: var(--text-2xs);
    letter-spacing: 0.1em;
    font-variant-numeric: tabular-nums;
    opacity: 0.65;
  }
  .panel {
    min-width: 0;
    max-width: 880px;
  }

  /* ---------- wide: a section list beside the content ---------- */
  @container settings (min-width: 760px) {
    .body {
      grid-template-columns: minmax(180px, 240px) minmax(0, 1fr);
      gap: clamp(32px, 5cqi, 80px);
      align-items: start;
    }
    .index {
      top: 84px;
      margin: 0;
      padding: 0;
      background: none;
    }
    .tabs {
      flex-direction: column;
      gap: 0;
      overflow: visible;
      border-top: 1px solid var(--s-line);
    }
    .tab {
      gap: 14px;
      min-height: 48px;
      padding: 0 4px;
      border: 0;
      border-bottom: 1px solid var(--s-line);
      border-radius: 0;
      font-family: var(--font-serif);
      font-size: 24px;
      font-weight: 400;
      line-height: 48px;
      text-align: left;
    }
    .tab:hover {
      background: none;
    }
    .tab:hover .tab-label {
      transform: translateX(4px);
    }
    .tab-label {
      transition: transform var(--dur-2) var(--ease-out);
    }
    .tab[aria-selected='true'] {
      background: none;
      color: inherit;
      border-color: var(--s-line);
    }
    .tab[aria-selected='true'] .tab-label {
      text-decoration: underline;
      text-decoration-thickness: 1px;
      text-underline-offset: 6px;
    }
    .tab[aria-selected='true'] .no {
      color: var(--s-accent);
      opacity: 1;
    }
    .no {
      font-family: var(--font-sans);
      width: 2ch;
    }
    .tab:focus-visible {
      border-radius: 2px;
    }
  }
  @container settings (max-width: 460px) {
    .to {
      display: none;
    }
    .meta .poster-label:last-child {
      display: none;
    }
  }
  :global([data-motion='reduced']) .tab-label {
    transition: none;
    transform: none !important;
  }
</style>
