<script lang="ts">
  import { search } from '../../lib/stores/search.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon, { type IconName } from '../Icon.svelte';

  interface Toggle {
    id: string;
    icon: IconName;
    label: string;
    hint: string;
    on: boolean;
    toggle: () => void;
  }

  const toggles: Toggle[] = $derived([
    {
      id: 'songs',
      icon: 'note',
      label: 'Songs',
      hint: 'Show YouTube Music songs',
      on: search.showSongs,
      toggle: () => (search.showSongs = !search.showSongs),
    },
    {
      id: 'videos',
      icon: 'video',
      label: 'Videos',
      hint: 'Show regular YouTube results',
      on: search.showVideos,
      toggle: () => (search.showVideos = !search.showVideos),
    },
    {
      id: 'theme',
      icon: ui.theme === 'dark' ? 'moon' : 'sun',
      label: ui.theme === 'dark' ? 'Dark' : 'Light',
      hint: 'Dark theme',
      on: ui.theme === 'dark',
      toggle: () => ui.toggleTheme(),
    },
  ]);
</script>

<div class="panel" role="group" aria-label="Display options">
  {#each toggles as t (t.id)}
    <button class="toggle" class:on={t.on} aria-pressed={t.on} title={t.hint} onclick={t.toggle}>
      <span class="ico">
        {#key t.icon}
          <span class="ico-inner"><Icon name={t.icon} size={20} /></span>
        {/key}
      </span>
      <span class="lbl">{t.label}</span>
      <span class="sr-only">{t.hint}</span>
    </button>
  {/each}
  <span class="mark pixel" aria-hidden="true">33</span>
</div>

<style>
  .panel {
    position: relative;
    display: flex;
    gap: 6px;
    padding: 18px 18px 30px;
    border-radius: var(--radius-l);
    background: var(--panel);
    color: var(--panel-fg);
    width: max-content;
    overflow: hidden;
  }
  .toggle {
    position: relative;
    display: grid;
    justify-items: center;
    gap: 6px;
    width: 56px;
    padding: 8px 0 6px;
    border-radius: var(--radius-s);
    color: var(--panel-muted);
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .toggle::before {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: rgba(255, 255, 255, 0.1);
    opacity: 0;
    transform: scale(0.85);
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-3) var(--ease-spring);
  }
  .toggle.on {
    color: var(--panel-fg);
  }
  .toggle.on::before {
    opacity: 1;
    transform: none;
  }
  .toggle:hover {
    transform: translateY(-2px);
  }
  .toggle:active {
    transform: scale(0.94);
  }
  .ico {
    position: relative;
    display: grid;
    width: 20px;
    height: 20px;
  }
  .ico-inner {
    grid-area: 1 / 1;
    animation: pop var(--dur-3) var(--ease-spring) both;
  }
  .lbl {
    position: relative;
    font-size: 9px;
    font-weight: 600;
    letter-spacing: var(--tracking-caps);
    text-transform: uppercase;
  }
  .mark {
    position: absolute;
    right: 14px;
    bottom: -6px;
    font-size: 34px;
    line-height: 1;
    color: var(--panel-fg);
    opacity: 0.9;
    pointer-events: none;
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: rotate(-60deg) scale(0.5);
    }
  }
</style>
