<script lang="ts">
  /**
   * About: name, version (from the Tauri app in the desktop build, else package.json) and the
   * licences of what ships in the window. No backend status here: there is no IPC for it.
   */
  import { onMount } from 'svelte';
  import pkg from '../../../package.json';
  import { getBackend } from '../../lib/ipc';
  import SettingsSection from './SettingsSection.svelte';
  import type { SettingsSectionInfo } from './sections';

  let { info }: { info: SettingsSectionInfo } = $props();

  let version = $state(pkg.version);
  let build = $state<'desktop' | 'preview' | null>(null);

  onMount(() => {
    let live = true;
    void getBackend().then(async (b) => {
      if (!live) return;
      build = b.kind === 'tauri' ? 'desktop' : 'preview';
      if (b.kind !== 'tauri') return;
      try {
        const { getVersion } = await import('@tauri-apps/api/app');
        const v = await getVersion();
        if (live) version = v;
      } catch {
        /* keep package.json's version */
      }
    });
    return () => (live = false);
  });

  const CREDITS: { name: string; licence: string; note: string }[] = [
    { name: 'Tauri 2', licence: 'MIT or Apache-2.0', note: 'Desktop shell' },
    { name: 'Svelte 5', licence: 'MIT', note: 'Interface' },
    { name: 'GSAP', licence: 'GSAP Standard License', note: 'Menu animation' },
    { name: 'CardNav (Svelte Bits)', licence: 'MIT + Commons Clause', note: 'Top navigation' },
    { name: 'Inter Tight, Instrument Serif, Silkscreen', licence: 'SIL OFL 1.1', note: 'Typefaces' },
    { name: 'RustyPipe, Symphonia, cpal', licence: 'Open-source (see each crate)', note: 'Search and audio' },
    { name: 'yt-dlp', licence: 'Unlicense', note: 'Stream lookup helper' },
  ];
</script>

<SettingsSection {info}>
  <div class="id">
    <span class="mark pixel" aria-label="Groove 33">Groove<span class="slash">/</span>33</span>
    <dl class="facts">
      <div><dt class="poster-label">Version</dt><dd>{version}</dd></div>
      <div>
        <dt class="poster-label">Build</dt>
        <dd>{build === 'desktop' ? 'Desktop app' : build === 'preview' ? 'Browser preview (mock player)' : '…'}</dd>
      </div>
    </dl>
  </div>

  <div class="credits">
    <h3 class="poster-label">Licences</h3>
    <p class="note">Groove is a personal project with no licence of its own yet. It is built on:</p>
    <ul>
      {#each CREDITS as c (c.name)}
        <li>
          <span class="name">{c.name}</span>
          <span class="what">{c.note}</span>
          <span class="lic">{c.licence}</span>
        </li>
      {/each}
    </ul>
    <p class="note">YouTube and YouTube Music are trademarks of Google LLC. Groove is not affiliated with them.</p>
  </div>
</SettingsSection>

<style>
  .id {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-5) 0;
    border-top: 1px solid var(--s-line);
  }
  .mark {
    font-size: clamp(28px, 6cqi, 44px);
    line-height: 1;
  }
  .slash {
    color: var(--s-accent);
    margin: 0 2px;
  }
  .facts {
    display: flex;
    gap: var(--space-6);
    margin: 0;
  }
  .facts div {
    display: grid;
    gap: 2px;
  }
  dd {
    margin: 0;
    font-size: var(--text-md);
    font-variant-numeric: tabular-nums;
  }
  .credits {
    padding: var(--space-4) 0;
    border-top: 1px solid var(--s-line);
  }
  .credits h3 {
    margin: 0 0 var(--space-2);
  }
  .note {
    margin: 0 0 var(--space-3);
    max-width: 62ch;
    font-size: var(--text-sm);
    color: var(--s-muted);
  }
  ul {
    margin: 0 0 var(--space-4);
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--space-3);
    padding: 7px 0;
    border-top: 1px solid var(--s-line);
    font-size: var(--text-sm);
  }
  .name {
    font-weight: 550;
  }
  .what,
  .lic {
    color: var(--s-muted);
  }
  @container settings (max-width: 520px) {
    li {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .what {
      display: none;
    }
  }
</style>
