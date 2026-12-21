<script lang="ts">
  /**
   * The song title set huge across the poster (IRIS): flat, tight, uppercase sans, on one or
   * two lines (splitTitle), fitted so the longest line fills the box width, capped by the page
   * (--giant-min / --giant-max). The first line's foot stands on the band's bottom edge
   * (--band-h: the box is pulled up by one line), so the first line always sits whole on the
   * paper; a second line runs on, behind the sleeve and the turntable.
   *
   * Two copies are drawn from the same markup and the same fit, so their letters register:
   * - `fill` (behind the scene): the solid ink letters;
   * - `thru` (above the scene): the same letters as a hairline outline, which the page clips to
   *   the sleeve and plinth, so where the title passes behind the vinyl it still reads.
   * The full title is always set as readable text in the deck, so both copies are decorative.
   *
   * Track change is the page's one dealt moment: the old title wipes up out of its lines and
   * the new one rises into them (transform only; instant under reduced motion).
   */
  import { cubicIn, cubicOut } from 'svelte/easing';
  import { ui } from '../../lib/stores/ui.svelte';
  import { splitTitle } from './scene';

  let { text, enter = false, variant = 'fill' }: { text: string; enter?: boolean; variant?: 'fill' | 'thru' } = $props();

  const lines = $derived(splitTitle(text));

  let box: HTMLDivElement | undefined = $state();
  let measure: HTMLSpanElement | undefined = $state();
  /** Font size (px) at which the longest line exactly fills the box width. */
  let fit = $state(0);

  $effect(() => {
    const b = box;
    const m = measure;
    if (!b || !m) return;
    void lines;
    const run = () => {
      // The measuring copies are set at 100px; width scales linearly with font size.
      let widest = 0;
      for (const el of Array.from(m.children) as HTMLElement[]) widest = Math.max(widest, el.offsetWidth);
      if (widest > 0 && b.clientWidth > 0) fit = (100 * b.clientWidth * 0.985) / widest;
    };
    run();
    const ro = new ResizeObserver(run);
    ro.observe(b);
    void document.fonts?.ready.then(run);
    return () => ro.disconnect();
  });

  function wipeOut(_node: Element) {
    return {
      duration: ui.reducedMotion ? 0 : 380,
      easing: cubicIn,
      css: (t: number, u: number) => `transform: translateY(${(-u * 108).toFixed(2)}%); opacity: ${t.toFixed(3)}`,
    };
  }
  function riseIn(_node: Element) {
    return {
      delay: ui.reducedMotion ? 0 : 200,
      duration: ui.reducedMotion ? 0 : 760,
      easing: cubicOut,
      css: (_t: number, u: number) => `transform: translateY(${(u * 108).toFixed(2)}%)`,
    };
  }
</script>

<div
  class="giant {variant}"
  bind:this={box}
  style:--fit={fit > 0 ? `${fit.toFixed(2)}px` : null}
  aria-hidden="true"
>
  <span class="measure" bind:this={measure}>
    {#each lines as l, i (i)}<span>{l}</span>{/each}
  </span>
  {#key text}
    <span class="lines" class:enter in:riseIn out:wipeOut>
      {#each lines as l, i (i)}<span class="line">{l}</span>{/each}
    </span>
  {/key}
</div>

<style>
  .giant {
    position: relative;
    display: grid;
    min-width: 0;
    overflow: hidden;
    font-family: var(--font-heavy);
    font-weight: 600;
    letter-spacing: -0.055em;
    text-transform: uppercase;
    color: color-mix(in oklab, var(--art-ink) var(--np-giant-mix, 90%), var(--art-accent));
    font-size: clamp(var(--giant-min, 28px), var(--fit, 12vw), var(--giant-max, 220px));
    /* Uppercase cap height: the line box is the letters, nothing more. */
    line-height: 0.74;
    /* One line is 0.84em tall (0.74 + 0.1 accent room): pull the box up by one line so the
       first line's foot sits on the bottom of the band the page reserves (--band-h). */
    margin-top: calc(var(--band-h, 0.84em) - 0.84em);
    transition: color var(--poster-fade, 0.6s);
  }
  /* The outline copy: hairline letters, no fill. The page blends and clips it. */
  .thru {
    color: transparent;
    -webkit-text-stroke: max(1px, 0.012em) #fff;
  }
  .lines {
    grid-area: 1 / 1;
    display: grid;
    min-width: 0;
  }
  .line {
    display: block;
    min-width: 0;
    /* Room for accents above the caps; the box clip is the moment's mask. */
    padding-top: 0.1em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .measure {
    position: absolute;
    left: 0;
    top: 0;
    display: grid;
    justify-items: start;
    visibility: hidden;
    pointer-events: none;
    font-size: 100px;
    white-space: nowrap;
  }
  /* Hero entrance: the lines rise once out of their own mask. */
  .lines.enter {
    animation: rise 900ms var(--ease-out) both;
  }
  @keyframes rise {
    from {
      translate: 0 108%;
    }
  }
  :global([data-motion='reduced']) .lines.enter {
    animation: none;
  }
</style>
