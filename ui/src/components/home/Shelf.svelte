<script lang="ts">
  /**
   * One Home feed shelf: a hairline, a tiny catalogue label, a serif title, then a horizontal
   * row that scrolls with snap points (hidden scrollbar, arrow buttons on hover / focus).
   * `layout="grid"` wraps instead of scrolling (the quick-access tiles). While loading with
   * nothing to show yet it draws skeletons; a failure shows an inline notice with Retry and
   * never hides data that is already there.
   */
  import type { Snippet } from 'svelte';
  import type { IpcError } from '../../lib/ipc';
  import type { ShelfStatus } from '../../lib/stores/feed.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import Icon from '../Icon.svelte';

  let {
    id,
    title,
    label,
    count,
    status = 'done',
    error = null,
    onretry,
    layout = 'scroll',
    skeleton = 'card',
    col = '168px',
    head,
    children,
  }: {
    id: string;
    title: string;
    label: string;
    /** Items on show; 0 with status 'done' renders nothing. */
    count: number;
    status?: ShelfStatus;
    error?: IpcError | null;
    onretry?: () => void;
    layout?: 'scroll' | 'grid';
    skeleton?: 'card' | 'row' | 'tile';
    /** Width of one scroll column. */
    col?: string;
    /** Extra controls on the right of the title. */
    head?: Snippet;
    children: Snippet;
  } = $props();

  const titleId = $derived(`${id}-title`);
  const loading = $derived((status === 'loading' || status === 'idle') && count === 0);
  const failed = $derived(status === 'error' && error !== null);
  const visible = $derived(count > 0 || loading || failed);

  let track: HTMLDivElement | undefined = $state();
  let canPrev = $state(false);
  let canNext = $state(false);

  function measure() {
    const el = track;
    if (!el || layout !== 'scroll') return;
    const max = el.scrollWidth - el.clientWidth;
    canPrev = el.scrollLeft > 2;
    canNext = el.scrollLeft < max - 2;
  }

  $effect(() => {
    const el = track;
    if (!el) return;
    void count;
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    el.addEventListener('scroll', measure, { passive: true });
    return () => {
      ro.disconnect();
      el.removeEventListener('scroll', measure);
    };
  });

  function page(dir: 1 | -1) {
    const el = track;
    if (!el) return;
    el.scrollBy({ left: dir * Math.max(160, el.clientWidth * 0.85), behavior: ui.reducedMotion ? 'auto' : 'smooth' });
  }

  const skeletons = $derived(skeleton === 'tile' ? 6 : skeleton === 'row' ? 3 : 6);
</script>

{#if visible}
  <section class="shelf" {id} aria-labelledby={titleId} aria-busy={loading}>
    <header class="head">
      <div class="titles">
        <span class="poster-label">{label}</span>
        <h2 class="title" id={titleId}>{title}</h2>
      </div>
      <div class="tools">
        {@render head?.()}
        {#if layout === 'scroll' && (canPrev || canNext)}
          <span class="arrows">
            <button class="arrow" aria-label="Scroll {title} back" title="Back" disabled={!canPrev} onclick={() => page(-1)}>
              <Icon name="chevronLeft" size={18} stroke={2} />
            </button>
            <button class="arrow" aria-label="Scroll {title} forward" title="More" disabled={!canNext} onclick={() => page(1)}>
              <Icon name="chevronRight" size={18} stroke={2} />
            </button>
          </span>
        {/if}
      </div>
    </header>

    {#if failed}
      <div class="fail" role="alert">
        <Icon name="alert" size={16} />
        <span class="fail-text">
          {error?.kind === 'network' ? 'Can’t reach YouTube Music.' : error?.kind === 'bot_check' ? 'YouTube wants a bot check.' : 'This shelf didn’t load.'}
          {#if count > 0}<span class="fail-sub">Showing the last copy.</span>{/if}
        </span>
        {#if onretry}
          <button class="retry" onclick={onretry}><Icon name="retry" size={14} /> Retry</button>
        {/if}
      </div>
    {/if}

    {#if loading}
      <p class="sr-only" role="status">Loading {title}</p>
      <div class="track {layout} skel-{skeleton}" style:--col={col} aria-hidden="true">
        {#each Array.from({ length: skeletons }, (_, i) => i) as i (i)}
          <span class="skel" style:--i={i}>
            {#if skeleton === 'row'}
              {#each [0, 1, 2, 3] as r (r)}<span class="srow"><i></i><b></b></span>{/each}
            {:else if skeleton === 'tile'}
              <i></i><b></b>
            {:else}
              <i></i><b></b><b class="short"></b>
            {/if}
          </span>
        {/each}
      </div>
    {:else if count > 0}
      <div class="track {layout}" style:--col={col} bind:this={track}>
        {@render children()}
      </div>
    {/if}
  </section>
{/if}

<style>
  .shelf {
    position: relative;
    display: grid;
    gap: 14px;
    min-width: 0;
    padding-top: 12px;
    border-top: 1px solid var(--line-strong);
  }
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 12px;
    min-width: 0;
  }
  .titles {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .title {
    margin: 0;
    font-family: var(--font-serif);
    font-size: clamp(26px, 3vw, 40px);
    font-weight: 400;
    line-height: 1;
    letter-spacing: -0.01em;
    color: var(--fg);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tools {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .arrows {
    display: flex;
    gap: 4px;
    opacity: 0;
    transition: opacity var(--dur-2) var(--ease-out);
  }
  .shelf:hover .arrows,
  .shelf:focus-within .arrows {
    opacity: 1;
  }
  @media (hover: none) {
    .arrows {
      display: none;
    }
  }
  .arrow {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
    color: var(--fg);
    transition:
      transform var(--dur-1) var(--ease-out),
      border-color var(--dur-2),
      opacity var(--dur-2);
  }
  .arrow:focus-visible {
    border-radius: 50%;
  }
  @media (hover: hover) and (pointer: fine) {
    .arrow:hover:not(:disabled) {
      border-color: var(--fg);
      transform: translateY(-1px);
    }
  }
  .arrow:active:not(:disabled) {
    transform: translateY(1px) scale(0.985);
  }
  .arrow:disabled {
    opacity: 0.3;
  }

  /* ---------- the row ---------- */
  .track {
    min-width: 0;
  }
  .track.scroll {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: var(--col);
    gap: 16px;
    overflow-x: auto;
    overflow-y: hidden;
    overscroll-behavior-x: contain;
    scroll-snap-type: x proximity;
    scroll-padding-inline: 4px;
    /* Room for focus rings and the 2px hover lift, without clipping. */
    padding: 6px 4px 8px;
    margin: -6px -4px -8px;
    scrollbar-width: none;
  }
  .track.scroll::-webkit-scrollbar {
    display: none;
  }
  .track.scroll > :global(*) {
    scroll-snap-align: start;
  }
  .track.grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 230px), 1fr));
    gap: 10px;
  }
  @media (max-width: 560px) {
    .track.grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 8px;
    }
    .track.scroll {
      gap: 12px;
    }
  }

  /* ---------- failure ---------- */
  .fail {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    max-width: 560px;
    padding: 10px 12px;
    border: 1px solid color-mix(in srgb, var(--danger) 40%, transparent);
    background: var(--danger-bg);
    font-size: 13px;
    color: var(--fg);
  }
  .fail :global(svg) {
    color: var(--danger);
  }
  .fail-text {
    flex: 1;
    min-width: 12ch;
  }
  .fail-sub {
    margin-left: 6px;
    color: var(--fg-muted);
  }
  .retry {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border: 1px solid var(--pill-line);
    font-size: 12.5px;
    font-weight: 500;
    color: var(--fg);
    transition: transform var(--dur-1) var(--ease-out);
  }
  @media (hover: hover) and (pointer: fine) {
    .retry:hover {
      transform: translateY(-1px);
    }
  }
  .retry:active {
    transform: translateY(1px) scale(0.985);
  }

  /* ---------- skeletons ---------- */
  .skel {
    display: grid;
    gap: 8px;
    align-content: start;
    animation: pulse 1.3s ease-in-out infinite;
    animation-delay: calc(var(--i) * 90ms);
  }
  .skel i,
  .skel b {
    display: block;
    background: var(--skeleton);
  }
  .skel i {
    aspect-ratio: 1;
  }
  .skel b {
    height: 11px;
    width: 80%;
  }
  .skel b.short {
    width: 50%;
    height: 9px;
  }
  .skel-tile .skel {
    grid-template-columns: 56px 1fr;
    align-items: center;
    height: 56px;
    background: var(--surface);
  }
  .skel-tile .skel i {
    width: 56px;
  }
  .skel-row .skel {
    gap: 12px;
  }
  .srow {
    display: grid;
    grid-template-columns: 48px 1fr;
    align-items: center;
    gap: 12px;
  }
  .srow i {
    width: 48px;
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
    }
  }
  :global([data-motion='reduced']) .skel {
    animation: none;
  }
</style>
