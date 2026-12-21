<script lang="ts">
  import { activeIndex, itemProgress, type LyricItem } from '../../lib/lyrics';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import { lyricsStore } from '../../lib/stores/lyrics.svelte';
  import { lyricTime } from '../../lib/lyric-offset';

  let { items, wordSynced }: { items: LyricItem[]; wordSynced: boolean } = $props();

  /** Light lines up a touch early so the eye arrives with the voice. */
  const LEAD_SECS = 0.12;
  /** Active line sits this far down the panel: a little above centre, calm. */
  const ANCHOR = 0.4;
  const MANUAL_HOLD_MS = 2600;

  let viewport: HTMLDivElement | undefined = $state();
  let list: HTMLOListElement | undefined = $state();
  let height = $state(0);

  const t = $derived(lyricTime(player.position(), LEAD_SECS, lyricsStore.effectiveOffsetMs));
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

  // ---- keyboard: one tab stop (the active line), arrows move between lines -----------
  const firstLine = $derived(items.findIndex((it) => it.kind === 'line'));
  const tabStop = $derived(
    active >= 0 && items[active]?.kind === 'line' ? active : nearestLine(Math.max(0, active), 1),
  );

  function nearestLine(from: number, dir: 1 | -1): number {
    for (let i = from; i >= 0 && i < items.length; i += dir) if (items[i]?.kind === 'line') return i;
    return firstLine;
  }

  function lineButton(i: number): HTMLButtonElement | null {
    return (list?.children[i] as HTMLElement | undefined)?.querySelector('.line-btn') ?? null;
  }

  function onListKey(e: KeyboardEvent) {
    const current = Number((e.target as HTMLElement).closest<HTMLElement>('[data-li]')?.dataset.li);
    if (!Number.isFinite(current)) return;
    let target = -1;
    if (e.key === 'ArrowDown') target = nearestLine(current + 1, 1);
    else if (e.key === 'ArrowUp') target = nearestLine(current - 1, -1);
    else if (e.key === 'Home') target = firstLine;
    else if (e.key === 'End') target = nearestLine(items.length - 1, -1);
    if (target < 0 || target === current) return;
    e.preventDefault();
    e.stopPropagation();
    lineButton(target)?.focus();
  }

  /** Keyboard focus on a line that is off-screen: bring it to the anchor (browse mode). */
  function onFocusIn(e: FocusEvent) {
    if (!viewport) return;
    // overflow:hidden still lets focus() scroll natively; undo that, we position by transform.
    viewport.scrollTop = 0;
    const li = (e.target as HTMLElement).closest<HTMLElement>('[data-li]');
    if (!li || Number(li.dataset.li) === active) return;
    browsing = true;
    manual = height * ANCHOR - li.offsetTop - follow;
    clearTimeout(browseTimer);
  }

  function onFocusOut(e: FocusEvent) {
    if (viewport?.contains(e.relatedTarget as Node | null)) return;
    clearTimeout(browseTimer);
    browseTimer = setTimeout(() => {
      browsing = false;
      manual = 0;
    }, MANUAL_HOLD_MS);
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
      const now = lyricTime(player.positionNow(), LEAD_SECS, lyricsStore.effectiveOffsetMs);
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
  data-own-scroll
  onwheel={onWheel}
  onfocusin={onFocusIn}
  onfocusout={onFocusOut}
>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <ol
    class="lines"
    bind:this={list}
    style:transform="translateY({follow + manual}px)"
    aria-label="Synced lyrics. Arrow keys move between lines, Enter jumps there."
    onkeydown={onListKey}
  >
    {#each items as item, i (i)}
      {@const s = phase(i)}
      {#if item.kind === 'gap'}
        <li class="gap {s}" aria-hidden="true" data-li={i}>
          <span class="dots"><span class="dot"></span><span class="dot"></span><span class="dot"></span></span>
        </li>
      {:else}
        <li
          class="line {s}"
          class:bg={item.background}
          style:--d={Math.min(4, Math.abs(i - active))}
          aria-current={s === 'active' ? 'true' : undefined}
          data-li={i}
        >
          <button
            class="line-btn"
            tabindex={i === tabStop ? 0 : -1}
            onclick={() => seekTo(item)}
            aria-label="{item.text}. Jump here"
          >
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
    mask-image: linear-gradient(180deg, transparent 0, #000 16%, #000 76%, transparent 100%);
  }
  .lines {
    list-style: none;
    margin: 0;
    padding: 0 8px 70cqh;
    text-align: center;
    transition: transform 720ms var(--ease-out);
    will-change: transform;
  }
  .browsing .lines {
    transition-duration: 120ms;
  }
  .reduced .lines {
    transition: none;
  }

  .line {
    margin: 0 0 var(--lyric-gap, clamp(12px, 2.4cqh, 26px));
    transform-origin: 50% 50%;
    transform: scale(0.955);
    /* Fades with distance from the active line, but never below ~0.5 so it stays readable. */
    opacity: calc(0.78 - var(--d) * 0.07);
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
    text-align: center;
    font-size: var(--lyric-size, clamp(20px, 7cqi, 36px));
    font-weight: 650;
    letter-spacing: -0.025em;
    line-height: 1.28;
    text-wrap: balance;
    color: var(--lyric-dim);
    border-radius: var(--radius-s);
    padding: 2px 6px;
    transition: color var(--dur-2) var(--ease-out);
  }
  .line:hover {
    opacity: 1;
  }
  /* The viewport clips horizontally, so draw the ring inside the button. */
  .line-btn:focus-visible {
    outline-offset: -2px;
  }
  .line:has(.line-btn:focus-visible) {
    opacity: 1;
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
    font-size: calc(var(--lyric-size, clamp(20px, 7cqi, 36px)) * 0.68);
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
    transform-origin: 50% 50%;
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

  /* Reduced motion: no scaling, lifting or breathing; colour still shows progress. */
  .reduced .line,
  .reduced .line.active,
  .reduced .line:hover {
    transform: none;
  }
  .reduced .line,
  .reduced .line-btn,
  .reduced .word,
  .reduced .gap {
    transition: none;
  }
  .reduced .word {
    transform: none !important;
  }
  .reduced .gap.active .dots {
    animation: none;
  }

  /* Short panels: a step smaller so the anchor keeps a few lines around it. */
  @container (height < 300px) {
    .line-btn {
      font-size: clamp(18px, 6cqi, 24px);
    }
    .line {
      margin-bottom: 8px;
    }
  }
</style>
