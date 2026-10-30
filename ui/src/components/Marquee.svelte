<script lang="ts">
  import { ui } from '../lib/stores/ui.svelte';

  interface Props {
    text: string;
    class?: string;
    /** Scroll speed in px/s. */
    speed?: number;
  }
  let { text, class: className = '', speed = 34 }: Props = $props();

  const GAP = 48;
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

  const run = $derived(textWidth > boxWidth + 1 && !ui.reducedMotion);
  const distance = $derived(textWidth + GAP);
  // Hold for ~12% of the cycle at the start so the beginning is readable.
  const duration = $derived(distance / speed / 0.88);
</script>

<span class="marquee {className}" class:run bind:this={box} title={run ? text : undefined}>
  {#key text}
    <span class="track" style:--dist="{distance}px" style:--dur="{duration}s" style:--gap="{GAP}px">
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
  }
  .track {
    display: block;
  }
  .copy {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .run {
    mask-image: linear-gradient(90deg, transparent 0, #000 14px, #000 calc(100% - 28px), transparent 100%);
    padding-left: 14px;
    margin-left: -14px;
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
  .run:hover .track {
    animation-play-state: paused;
  }
  @keyframes marquee {
    0%,
    12% {
      transform: translateX(0);
    }
    100% {
      transform: translateX(calc(-1 * var(--dist)));
    }
  }
</style>
