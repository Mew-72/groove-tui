<script lang="ts">
  import { player } from '../../lib/stores/player.svelte';
  import { lyricsStore } from '../../lib/stores/lyrics.svelte';
  import ErrorNotice from '../ErrorNotice.svelte';
  import Icon from '../Icon.svelte';
  import SyncedLyrics from './SyncedLyrics.svelte';
  import LyricsTiming from './LyricsTiming.svelte';

  const l = $derived(lyricsStore.lyrics);
</script>

<section class="lyrics" aria-label="Lyrics">
  {#if !player.track}
    <div class="state">
      <p class="big">Lyrics show up here.</p>
      <p>Play a song and they scroll along with it.</p>
    </div>
  {:else if lyricsStore.status === 'loading' || lyricsStore.status === 'idle'}
    <div class="skeleton" aria-busy="true" aria-label="Loading lyrics">
      {#each [78, 62, 84, 50, 70] as w, i (i)}<span style:width="{w}%" style:--i={i}></span>{/each}
    </div>
  {:else if lyricsStore.status === 'error' && lyricsStore.error}
    <div class="state">
      <ErrorNotice error={lyricsStore.error} context="Lyrics" compact onretry={() => lyricsStore.retry(player.track)} />
    </div>
  {:else if lyricsStore.status === 'none' || !l}
    <div class="state">
      <span class="ico"><Icon name="note" size={28} /></span>
      <p class="big">No lyrics for this one.</p>
      <p>Instrumental, or not in the lyrics catalogue yet.</p>
    </div>
  {:else if l.kind === 'synced'}
    {#key lyricsStore.trackId}
      <div class="fill"><SyncedLyrics items={l.items} wordSynced={l.wordSynced} /></div>
    {/key}
  {:else}
    <div class="static">
      <p class="note">Not synced to the music</p>
      {#each l.lines as line, i (i)}
        {#if line}<p class="s-line">{line}</p>{:else}<span class="s-gap"></span>{/if}
      {/each}
    </div>
  {/if}
  {#if l?.source && lyricsStore.status === 'ready'}
    <p class="credit">
      Lyrics from {l.source}
      {#if l.kind === 'synced'}
        <span class="dot" aria-hidden="true">&middot;</span>
        <LyricsTiming
          value={lyricsStore.trackOffsetMs}
          onchange={(ms) => lyricsStore.setTrackOffset(ms)}
          label="Timing for this song"
        />
      {/if}
    </p>
  {/if}
</section>

<style>
  .lyrics {
    position: relative;
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .fill {
    flex: 1;
    min-height: 0;
    animation: in var(--dur-3) var(--ease-out) both;
  }
  :global([data-motion='reduced']) .fill {
    animation: none;
  }
  .state {
    margin: auto;
    max-width: 420px;
    text-align: center;
    color: var(--np-fg-muted);
    animation: in var(--dur-3) var(--ease-out) both;
  }
  :global([data-motion='reduced']) .state {
    animation: none;
  }
  .state p {
    margin: 0 0 6px;
  }
  .big {
    color: var(--fg);
    font-size: clamp(18px, 4.4cqi, 24px);
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.15;
  }
  .ico {
    display: inline-block;
    margin-bottom: 10px;
    color: var(--np-fg-faint);
  }
  .skeleton {
    display: grid;
    justify-items: center;
    gap: 18px;
    padding-top: 18%;
  }
  .skeleton span {
    height: 22px;
    border-radius: var(--radius-thumb);
    background: var(--skeleton);
    animation: pulse 1.3s ease-in-out infinite;
    animation-delay: calc(var(--i) * 110ms);
  }
  :global([data-motion='reduced']) .skeleton span {
    animation: none;
  }
  .static {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 8px 12%;
    text-align: center;
    mask-image: linear-gradient(180deg, #000 85%, transparent);
  }
  .note {
    margin: 0 0 var(--space-3);
    font-size: var(--text-xs);
    color: var(--np-fg-muted);
  }
  .s-line {
    margin: 0 0 6px;
    font-size: calc(var(--lyric-size, clamp(20px, 7cqi, 36px)) * 0.8);
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.4;
    text-wrap: balance;
    color: var(--lyric-sung);
  }
  .s-gap {
    display: block;
    height: 16px;
  }
  /* In the flow, under the lyrics, so it never covers a line. */
  .credit {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 4px 8px;
    text-align: center;
    margin: var(--space-2) 0 2px;
    font-size: var(--text-xs);
    color: var(--np-fg-muted);
  }
  @keyframes in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
    }
  }
</style>
