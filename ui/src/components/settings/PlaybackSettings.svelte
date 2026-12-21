<script lang="ts">
  import { lyricsStore } from '../../lib/stores/lyrics.svelte';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import LyricsTiming from '../now/LyricsTiming.svelte';
  import SettingRow from './SettingRow.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import Switch from './Switch.svelte';
  import type { SettingsSectionInfo } from './sections';

  let { info }: { info: SettingsSectionInfo } = $props();

  const volumePct = $derived(Math.round(player.volume * 100));
</script>

<SettingsSection {info}>
  <SettingRow
    label="Pick up where you left off"
    hint="On launch, load the last song at the same spot, paused, with its queue. Off forgets the saved spot."
  >
    {#snippet control({ labelId, hintId })}
      <Switch
        checked={ui.resumeOnLaunch}
        onchange={(v) => ui.setResumeOnLaunch(v)}
        labelledby={labelId}
        describedby={hintId}
      />
    {/snippet}
  </SettingRow>

  <SettingRow label="Lyrics on Now playing" hint="Synced line by line when the song has timed lyrics. L toggles it.">
    {#snippet control({ labelId, hintId })}
      <Switch checked={lyricsStore.open} onchange={() => lyricsStore.toggle()} labelledby={labelId} describedby={hintId} />
    {/snippet}
  </SettingRow>

  <SettingRow
    label="Lyrics timing (all songs)"
    hint="Lines lighting up before the singer? Press + to delay them. Bluetooth headphones usually need about +0.2 s. You can also fix a single song under its lyrics."
  >
    {#snippet control({ labelId })}
      <LyricsTiming
        value={lyricsStore.globalOffsetMs}
        onchange={(ms) => lyricsStore.setGlobalOffset(ms)}
        labelledby={labelId}
      />
    {/snippet}
  </SettingRow>

  <SettingRow label="Volume" hint="Groove opens at the volume you last set. ↑ and ↓ change it anywhere.">
    {#snippet control({ labelId, hintId })}
      <span class="vol">
        <input
          type="range"
          min="0"
          max="100"
          step="1"
          value={volumePct}
          aria-labelledby={labelId}
          aria-describedby={hintId}
          aria-valuetext="{volumePct}%"
          oninput={(e) => void player.setVolume(Number(e.currentTarget.value) / 100)}
        />
        <span class="pct" aria-hidden="true">{volumePct}%</span>
      </span>
    {/snippet}
  </SettingRow>
</SettingsSection>

<style>
  .vol {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
  }
  input[type='range'] {
    width: clamp(140px, 22cqi, 220px);
    accent-color: var(--s-ink);
  }
  .pct {
    min-width: 4ch;
    text-align: right;
    font-size: var(--text-sm);
    font-variant-numeric: tabular-nums;
    color: var(--s-muted);
  }
</style>
