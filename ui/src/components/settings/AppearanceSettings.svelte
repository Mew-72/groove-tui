<script lang="ts">
  import { ui, type MotionPref, type ThemePref } from '../../lib/stores/ui.svelte';
  import Segmented from './Segmented.svelte';
  import SettingRow from './SettingRow.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import Switch from './Switch.svelte';
  import type { SettingsSectionInfo } from './sections';

  let { info }: { info: SettingsSectionInfo } = $props();

  const THEMES: { value: ThemePref; label: string }[] = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];
  const MOTION: { value: MotionPref; label: string }[] = [
    { value: 'system', label: 'System' },
    { value: 'reduce', label: 'Reduce' },
    { value: 'full', label: 'Full' },
  ];

  const themeHint = $derived(
    ui.themePref === 'system'
      ? `Follows Windows, now ${ui.theme}. T switches light and dark.`
      : 'T switches light and dark.',
  );
  const motionHint = $derived(
    ui.motionPref === 'system'
      ? `Follows Windows, motion is ${ui.reducedMotion ? 'reduced' : 'full'} now.`
      : ui.reducedMotion
        ? 'Animations are cut back to instant changes and parallax is off.'
        : 'Every animation plays.',
  );
</script>

<SettingsSection {info}>
  <SettingRow label="Theme" hint={themeHint}>
    {#snippet control({ labelId, hintId })}
      <Segmented
        options={THEMES}
        value={ui.themePref}
        onchange={(v) => ui.setThemePref(v)}
        labelledby={labelId}
        describedby={hintId}
      />
    {/snippet}
  </SettingRow>

  <SettingRow label="Motion" hint={motionHint}>
    {#snippet control({ labelId, hintId })}
      <Segmented
        options={MOTION}
        value={ui.motionPref}
        onchange={(v) => ui.setMotionPref(v)}
        labelledby={labelId}
        describedby={hintId}
      />
    {/snippet}
  </SettingRow>

  <SettingRow
    label="Colours from cover art"
    hint="Tint the pages with the current song's sleeve. Off keeps the house cream and purple."
  >
    {#snippet control({ labelId, hintId })}
      <Switch checked={ui.coverColors} onchange={(v) => ui.setCoverColors(v)} labelledby={labelId} describedby={hintId} />
    {/snippet}
  </SettingRow>

  <SettingRow
    label="Parallax"
    hint={ui.reducedMotion
      ? 'Paused while motion is reduced.'
      : 'Poster layers drift a little with the pointer and on scroll.'}
  >
    {#snippet control({ labelId, hintId })}
      <Switch
        checked={ui.parallax}
        onchange={(v) => ui.setParallax(v)}
        labelledby={labelId}
        describedby={hintId}
        disabled={ui.reducedMotion}
      />
    {/snippet}
  </SettingRow>
</SettingsSection>
