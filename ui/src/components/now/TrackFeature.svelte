<script lang="ts">
  /** Lyrics-off view: big editorial track info and the next few songs. */
  import { cleanTitle, formatTime } from '../../lib/format';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';

  const track = $derived(player.track);
  const title = $derived(track ? cleanTitle(track.title) : 'Nothing on the platter');
  const upNext = $derived(player.queue.slice(0, 3));
</script>

<section class="feature" aria-label="Track details">
  {#key track?.id ?? 'none'}
    <div class="head">
      <h2 class="title" class:long={title.length > 26} title={track?.title}>{title}</h2>
      {#if track}
        <p class="artist">{track.artists || 'Unknown artist'}</p>
        <ul class="facts">
          <li>{track.from_youtube ? 'YouTube' : 'YouTube Music'}</li>
          {#if track.duration_secs}<li>{formatTime(track.duration_secs)}</li>{/if}
          <li>33⅓ rpm</li>
        </ul>
      {:else}
        <p class="artist">Search for a song to drop the needle.</p>
        <button class="cta" onclick={() => ui.go('home')}><Icon name="search" size={16} /> Find a song</button>
      {/if}
    </div>
  {/key}

  {#if upNext.length > 0}
    <div class="next">
      <p class="next-head caps">Up next</p>
      <ol>
        {#each upNext as t, i (t.id + i)}
          <li style:--i={i}>
            <span class="n">{String(i + 1).padStart(2, '0')}</span>
            <span class="nt">{cleanTitle(t.title)}</span>
            <span class="na">{t.artists}</span>
          </li>
        {/each}
      </ol>
    </div>
  {/if}
</section>

<style>
  .feature {
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: clamp(20px, 4vh, 40px);
    padding-bottom: var(--space-5);
  }
  .head {
    animation: rise 620ms var(--ease-out) both;
  }
  .title {
    margin: 0;
    font-size: clamp(32px, min(15cqi, 16cqh), 84px);
    font-weight: 600;
    letter-spacing: var(--tracking-display);
    line-height: 0.92;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .title.long {
    font-size: clamp(26px, min(10cqi, 11cqh), 56px);
  }
  .artist {
    margin: clamp(6px, 3cqh, 14px) 0 0;
    font-size: clamp(15px, min(4.4cqi, 6cqh), 22px);
    color: var(--fg-muted);
    letter-spacing: -0.02em;
  }
  .facts {
    list-style: none;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: clamp(10px, 5cqh, 22px) 0 0;
    padding: 0;
  }
  .facts li {
    height: 26px;
    padding: 0 12px;
    display: inline-flex;
    align-items: center;
    border-radius: var(--radius-pill);
    border: 1px solid var(--line-strong);
    font-size: 12px;
    color: var(--fg-muted);
  }
  .cta {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin-top: 22px;
    height: 38px;
    padding: 0 18px;
    border-radius: var(--radius-pill);
    background: var(--pill-solid-bg);
    color: var(--pill-solid-fg);
    font-weight: 600;
    font-size: 14px;
    transition: transform var(--dur-2) var(--ease-spring);
  }
  .cta:hover {
    transform: translateY(-2px);
  }
  .next {
    border-top: 1px solid var(--line);
    padding-top: 16px;
  }
  .next-head {
    margin: 0 0 10px;
    color: var(--fg-faint);
  }
  .next ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  .next li {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr) minmax(0, auto);
    gap: 12px;
    align-items: baseline;
    font-size: 14px;
    animation: rise var(--dur-3) var(--ease-out) both;
    animation-delay: calc(120ms + var(--i) * 60ms);
  }
  .n {
    font-family: var(--font-pixel);
    font-size: 11px;
    color: var(--fg-faint);
  }
  .nt {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .na {
    color: var(--fg-muted);
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 180px;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
  }

  /* Drop secondary detail before anything has to squeeze (panel body is a size container). */
  @container (height < 330px) {
    .next {
      display: none;
    }
  }
  @container (height < 190px) {
    .facts {
      display: none;
    }
  }
</style>
