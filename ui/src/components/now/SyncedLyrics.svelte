<script lang="ts">
  import { activeIndex, itemProgress, type LyricItem } from '../../lib/lyrics';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';

  let { items, wordSynced }: { items: LyricItem[]; wordSynced: boolean } = $props();

  /** Light lines up a touch early so the eye arrives with the voice. */
  const LEAD_SECS = 0.12;
  /** Active line sits this far down the panel. */
  const ANCHOR = 0.3;
  const MANUAL_HOLD_MS = 2600;

  let viewport: HTMLDivElement | undefined = $state();
  let list: HTMLOListElement | undefined = $state();
  let height = $state(0);

  const t = $derived(player.position() + LEAD_SECS);
  const active = $derived(activeIndex(items, t));

  // ---- follow scroll: transform the list so the active line sits at the anchor --------
  let follow = $state(0);
  let manual = $state(0);
  let browsing = $state(false);
  let browseTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    void height;
    const idx = Math.max(0, active);
    const el = list?.children[idx] as HTMLElement | undefined;
    if (!el) return;
    follow = height * ANCHOR - el.offsetTop - (active < 0 ? 0 : el.offsetHeight * 0.1);
  });

  // The viewport doesn't scroll natively (overflow hidden), so no preventDefault is needed.
  function onWheel(e: WheelEvent) {
    browsing = true;
    const max = list ? list.scrollHeight : 0;
    manual = Math.max(-max, Math.min(max, manual - e.deltaY));
    clearTimeout(browseTimer);
    browseTimer = setTimeout(() => {
      browsing = false;
      manual = 0;
    }, MANUAL_HOLD_MS);
  }

  function seekTo(item: LyricItem) {
    browsing = false;
    manual = 0;
    void player.seek(item.start);
  }

  // ---- per-frame word fill / interlude dots, written straight to the DOM -------------
  $effect(() => {
    const idx = active;
    const item = items[idx];
    const el = list?.children[idx] as HTMLElement | undefined;
    if (!item || !el) return;
    const words = item.kind === 'line' && item.words ? Array.from(el.querySelectorAll<HTMLElement>('.word')) : [];
    const dots = item.kind === 'gap' ? Array.from(el.querySelectorAll<HTMLElement>('.dot')) : [];
    if (words.length === 0 && dots.length === 0) return;

    const paint = () => {
      const now = player.positionNow() + LEAD_SECS;
      if (item.kind === 'line' && item.words) {
        item.words.forEach((w, i) => {
          const node = words[i];
          if (!node) return;
          const p = itemProgress(w, now);
          // Ease-out fill with a small lift while the word is being sung.
          const e = 1 - (1 - p) * (1 - p);
          node.style.setProperty('--fill', e.toFixed(3));
          node.style.transform = `translateY(${(-2 * e).toFixed(2)}px)`;
        });
      } else if (item.kind === 'gap') {
        const p = itemProgress(item, now);
        dots.forEach((d, i) => {
          const local = Math.min(1, Math.max(0, p * 3 - i));
          d.style.opacity = (0.25 + 0.75 * local).toFixed(3);
          d.style.transform = `scale(${(0.75 + 0.35 * local).toFixed(3)})`;
        });
      }
    };

    paint();
    if (player.status !== 'playing') return;
    let raf = requestAnimationFrame(function loop() {
      paint();
      raf = requestAnimationFrame(loop);
    });
    return () => {
      cancelAnimationFrame(raf);
      // Finish the line cleanly when moving on.
      for (const w of words) {
        w.style.setProperty('--fill', '1');
        w.style.transform = '';
      }
    };
  });

  function phase(i: number): 'past' | 'active' | 'future' {
    return i < active ? 'past' : i === active ? 'active' : 'future';
  }
</script>

<div
  class="viewport"
  class:browsing
  class:word-synced={wordSynced}
  class:reduced={ui.reducedMotion}
  bind:this={viewport}
  bind:clientHeight={height}
  onwheel={onWheel}
>
  <ol class="lines" bind:this={list} style:transform="translateY({follow + manual}px)">
    {#each items as item, i (i)}
      {@const s = phase(i)}
      {#if item.kind === 'gap'}
        <li class="gap {s}" aria-hidden="true">
          <span class="dots"><span class="dot"></span><span class="dot"></span><span class="dot"></span></span>
        </li>
      {:else}
        <li
          class="line {s}"
          class:bg={item.background}
          style:--d={Math.min(4, Math.abs(i - active))}
          aria-current={s === 'active' ? 'true' : undefined}
        >
          <button class="line-btn" onclick={() => seekTo(item)} aria-label="{item.text}. Jump here">
            {#if item.words}
              {#each item.words as w, wi (wi)}<span class="word" class:sung={s === 'past'}
                  ><span class="w-base">{w.text}</span><span class="w-hi" aria-hidden="true">{w.text}</span></span
                >{/each}
            {:else}
              {item.text}
            {/if}
          </button>
        </li>
      {/if}
    {/each}
  </ol>
</div>

<style>
  .viewport {
    position: relative;
    height: 100%;
    overflow: hidden;
    mask-image: linear-gradient(180deg, transparent 0, #000 12%, #000 78%, transparent 100%);
  }
  .lines {
    list-style: none;
    margin: 0;
    padding: 0 8px 40vh 0;
    transition: transform 720ms cubic-bezier(0.2, 0.9, 0.25, 1.04);
    will-change: transform;
  }
  .browsing .lines {
    transition-duration: 120ms;
  }
  .reduced .lines {
    transition: none;
  }

  .line {
    margin: 0 0 clamp(10px, 1.6vh, 18px);
    transform-origin: 0 50%;
    transform: scale(0.955);
    opacity: calc(0.62 - var(--d) * 0.1);
    transition:
      transform 620ms var(--ease-spring),
      opacity 420ms var(--ease-out);
  }
  .line.active {
    transform: none;
    opacity: 1;
  }
  .browsing .line {
    opacity: 0.75;
  }
  .line-btn {
    display: block;
    width: 100%;
    text-align: left;
    font-size: clamp(22px, 6.4cqi, 36px);
    font-weight: 700;
    letter-spacing: -0.03em;
    line-height: 1.18;
    color: var(--lyric-dim);
    border-radius: var(--radius-s);
    padding: 2px 6px;
    margin-left: -6px;
    transition: transform var(--dur-2) var(--ease-out);
  }
  .line-btn:hover {
    transform: translateX(4px);
  }
  .line.active .line-btn {
    color: var(--lyric-active);
  }
  /* Word-synced: the active line starts dim and words fill in as they are sung. */
  .word-synced .line.active .line-btn {
    color: var(--lyric-dim);
  }
  .line.past .line-btn {
    color: var(--lyric-sung);
  }
  .line.bg .line-btn {
    font-size: clamp(16px, 4.4cqi, 24px);
    font-weight: 600;
    font-style: italic;
  }

  .word {
    position: relative;
    display: inline-block;
    white-space: pre;
    --fill: 0;
    transition: transform 160ms linear;
  }
  .w-hi {
    position: absolute;
    inset: 0;
    color: var(--lyric-active);
    opacity: var(--fill);
    text-shadow: 0 0 18px color-mix(in srgb, var(--lyric-active) 35%, transparent);
  }
  .line:not(.active) .w-hi {
    opacity: 0;
  }
  .line.past .word {
    transform: none !important;
  }

  .gap {
    height: 0;
    overflow: visible;
    opacity: 0;
    transition: opacity 300ms var(--ease-out);
  }
  .gap.active {
    height: auto;
    opacity: 1;
    margin: 0 0 18px;
  }
  .dots {
    display: inline-flex;
    gap: 10px;
    padding: 10px 4px 6px;
    transform-origin: 20px 50%;
  }
  .gap.active .dots {
    animation: breathe 2.4s ease-in-out infinite;
  }
  .dot {
    width: 13px;
    height: 13px;
    border-radius: 50%;
    background: var(--lyric-active);
    opacity: 0.25;
    transform: scale(0.75);
  }
  @keyframes breathe {
    50% {
      transform: scale(1.12);
    }
  }
</style>
