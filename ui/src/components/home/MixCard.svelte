<script lang="ts">
  /**
   * A mix built around one seed song: a flat colour card (the seed cover's accent, a hashed
   * colour until it is read) with the mix name set large and the seed sleeve in the corner.
   * Click: fetch the radio (cached) and play the seed then the mix; the queue button appends
   * the same list.
   */
  import type { MixSeed } from '../../lib/feed-build';
  import { inkOn } from '../../lib/feed-build';
  import { toIpcError } from '../../lib/ipc';
  import { extractPalette } from '../../lib/palette';
  import { feed } from '../../lib/stores/feed.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Cover from '../Cover.svelte';
  import Icon from '../Icon.svelte';
  import { displayTitle, playList, queueList } from './track-actions';

  let { mix, index }: { mix: MixSeed; index: number } = $props();

  let read = $state<string | null>(null);
  const color = $derived(read ?? mix.color);
  const ink = $derived(inkOn(color));
  let busy = $state<'play' | 'queue' | null>(null);

  // A string derived, so a new `mix` object for the same seed cover (every library change
  // rebuilds the mixes) does not reset the read colour back to the hashed fallback.
  const coverUrl = $derived(ui.coverColors ? (mix.seed.cover_url ?? null) : null);

  $effect(() => {
    const url = coverUrl;
    const theme = ui.theme;
    read = null;
    if (!url) return;
    let alive = true;
    void extractPalette(url, theme).then((p) => {
      if (alive) read = p.accent;
    });
    return () => {
      alive = false;
    };
  });

  async function tracks() {
    const radio = await feed.radio(mix.seed);
    return [mix.seed, ...radio];
  }

  async function run(kind: 'play' | 'queue') {
    if (busy) return;
    busy = kind;
    try {
      const list = await tracks();
      if (kind === 'play') playList(list, mix.name);
      else await queueList(list, mix.name);
    } catch (error) {
      ui.flash(toIpcError(error).message);
    } finally {
      busy = null;
    }
  }
</script>

<div class="mix" style:--mix={color} style:--mix-ink={ink}>
  <button class="hit" onclick={() => run('play')} aria-label="Play {mix.name}, built from {displayTitle(mix.seed)}" aria-busy={busy === 'play'}>
    <span class="top">
      <span class="no">Mix · {String(index + 1).padStart(2, '0')}</span>
      <span class="disc" aria-hidden="true"></span>
    </span>
    <span class="name">{mix.name}</span>
    <span class="foot">
      <span class="sleeve" aria-hidden="true">
        <Cover url={mix.seed.cover_url} cssPx={44}><span class="fb pixel">33</span></Cover>
      </span>
      <span class="from">From {displayTitle(mix.seed)}</span>
    </span>
    <span class="play" class:busy={busy === 'play'} aria-hidden="true"><Icon name="play" size={18} /></span>
  </button>
  <button
    class="queue"
    aria-label="Add {mix.name} to the queue"
    title="Add mix to queue"
    disabled={busy !== null}
    onclick={() => run('queue')}
  >
    <Icon name="queue" size={16} />
  </button>
</div>

<style>
  .mix {
    position: relative;
    min-width: 0;
    transition: transform 180ms var(--ease-out);
  }
  .hit {
    position: relative;
    display: grid;
    grid-template-rows: auto 1fr auto;
    gap: 10px;
    width: 100%;
    aspect-ratio: 1;
    padding: 14px;
    overflow: hidden;
    text-align: left;
    background: var(--mix);
    color: var(--mix-ink);
    transition: background-color var(--poster-fade, 0.6s ease);
  }
  .hit:focus-visible {
    outline-offset: 3px;
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }
  .no {
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0.18em;
    text-transform: uppercase;
    opacity: 0.8;
  }
  .disc {
    width: 34%;
    aspect-ratio: 1;
    margin: -24% -24% 0 0;
    border-radius: 50%;
    background: color-mix(in oklab, var(--mix-ink) 18%, transparent);
  }
  .name {
    align-self: end;
    font-family: var(--font-serif);
    font-size: clamp(24px, 2.3vw, 32px);
    line-height: 0.98;
    letter-spacing: -0.01em;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    padding-top: 8px;
    padding-right: 40px;
    border-top: 1px solid color-mix(in oklab, var(--mix-ink) 40%, transparent);
  }
  .sleeve {
    flex: none;
    width: 30px;
    height: 30px;
    overflow: hidden;
    background: color-mix(in oklab, var(--mix-ink) 20%, var(--mix));
  }
  .sleeve :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .fb {
    font-size: 9px;
  }
  .from {
    min-width: 0;
    font-size: 12px;
    opacity: 0.85;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .play {
    position: absolute;
    right: 12px;
    bottom: 12px;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--mix-ink);
    color: var(--mix);
    transition: transform var(--dur-2) var(--ease-out);
  }
  .play.busy {
    animation: pulse 0.9s ease-in-out infinite;
  }
  .queue {
    position: absolute;
    top: 10px;
    right: 10px;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: var(--mix-ink);
    color: var(--mix);
    opacity: 0;
    transition:
      opacity var(--dur-2) var(--ease-out),
      transform var(--dur-1) var(--ease-out);
  }
  .queue:focus-visible {
    border-radius: 50%;
    opacity: 1;
  }
  .mix:hover .queue,
  .mix:focus-within .queue {
    opacity: 1;
  }
  .queue:disabled {
    opacity: 0.5;
  }
  .queue:active:not(:disabled) {
    transform: scale(0.92);
  }
  @media (hover: none) {
    .queue {
      opacity: 1;
    }
  }
  @media (hover: hover) and (pointer: fine) {
    .mix:hover {
      transform: translateY(-2px);
    }
    .hit:hover .play {
      transform: scale(1.06);
    }
  }
  .hit:active .play {
    transform: scale(0.94);
  }
  @keyframes pulse {
    50% {
      opacity: 0.5;
    }
  }
  :global([data-motion='reduced']) .mix,
  :global([data-motion='reduced']) .mix:hover {
    transform: none;
  }
  :global([data-motion='reduced']) .play.busy {
    animation: none;
  }
</style>
