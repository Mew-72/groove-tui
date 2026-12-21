<script lang="ts">
  import { ui } from '../lib/stores/ui.svelte';
  import { marqueeTiming } from '../lib/player-ui';

  interface Props {
    text: string;
    class?: string;
    /** Scroll speed in px/s (capped at MARQUEE_MAX_SPEED so it stays readable). */
    speed?: number;
  }
  let { text, class: className = '', speed = 22 }: Props = $props();

  const GAP = 56;
  let box: HTMLSpanElement | undefined = $state();
  let copy: HTMLSpanElement | undefined = $state();
  let textWidth = $state(0);
  let boxWidth = $state(0);

  $effect(() => {
    if (!box || !copy) return;
    void text;
    const measure = () => {
      if (!box || !copy) return;
      textWidth = copy.scrollWidth;
      boxWidth = box.clientWidth;
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(box);
    // Fonts load after first paint; re-measure when they do.
    void document.fonts?.ready.then(measure);
    return () => ro.disconnect();
  });

  const timing = $derived(marqueeTiming(textWidth, boxWidth, speed, GAP, ui.reducedMotion));
  const run = $derived(timing.run);
</script>

<!--
  Decorative scroll for text that does not fit. The full text is always available: as the
  accessible text (the duplicate copy is aria-hidden) and as a tooltip when it scrolls or is
  ellipsized. It holds still at the start of each cycle and pauses on hover / focus.
-->
<span class="marquee {className}" class:run bind:this={box} title={textWidth > boxWidth + 1 ? text : undefined}>
  {#key text}
    <span class="track" style:--dist="{timing.distance}px" style:--dur="{timing.duration}s" style:--gap="{GAP}px">
      <span class="copy" bind:this={copy}>{text}</span>
      {#if run}<span class="copy" aria-hidden="true">{text}</span>{/if}
    </span>
  {/key}
</span>

<style>
  .marquee {
    display: block;
    overflow: hidden;
    white-space: nowrap;
    min-width: 0;
    max-width: 100%;
  }
  .track {
    display: block;
  }
  .copy {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Soft edges so text fades out instead of being cut; padding keeps the first glyph clear
     of the left fade while it holds. */
  .run {
    mask-image: linear-gradient(90deg, transparent 0, #000 16px, #000 calc(100% - 32px), transparent 100%);
    padding-left: 16px;
    margin-left: -16px;
  }
  .run .track {
    display: inline-flex;
    gap: var(--gap);
    animation: marquee var(--dur) linear infinite;
    will-change: transform;
  }
  .run .copy {
    flex: none;
    overflow: visible;
  }
  .run:hover .track,
  .run:focus-within .track,
  :global(:hover > .marquee.run) .track,
  :global(:focus-visible > .marquee.run) .track {
    animation-play-state: paused;
  }
  /* Hold share matches MARQUEE_HOLD in lib/player-ui.ts. */
  @keyframes marquee {
    0%,
    22% {
      transform: translateX(0);
    }
    100% {
      transform: translateX(calc(-1 * var(--dist)));
    }
  }
</style>
