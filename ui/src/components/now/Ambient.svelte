<script lang="ts">
  /**
   * Dynamic background from the cover art. The cover is drawn into tiny canvases and scaled
   * up, so the browser's smoothing does the blurring (no CSS filter, nothing to re-blur per
   * frame). Three copies drift with slow rotate/scale animations: transform and opacity only.
   */
  let { cover, intensity = 1 }: { cover: string | null; intensity?: number } = $props();

  const SIZE = 18;
  // Layer 0 is a full-bleed wash; 1-3 are soft drifting blobs on top of it.
  const LAYERS = [0, 1, 2, 3];
  let canvases: HTMLCanvasElement[] = $state([]);
  let ready = $state(false);

  $effect(() => {
    const src = cover;
    ready = false;
    if (!src) return;
    let cancelled = false;
    const img = new Image();
    img.decoding = 'async';
    img.onload = () => {
      if (cancelled) return;
      canvases.forEach((c, i) => {
        const ctx = c?.getContext('2d');
        if (!ctx) return;
        ctx.clearRect(0, 0, SIZE, SIZE);
        // Each layer samples a different crop so the blobs differ.
        // (Size-less SVGs report 0; skip the crop for those.)
        const w = img.naturalWidth;
        const h = img.naturalHeight;
        if (!w || !h) {
          ctx.drawImage(img, 0, 0, SIZE, SIZE);
          return;
        }
        if (i === 0) {
          ctx.drawImage(img, 0, 0, SIZE, SIZE);
          return;
        }
        const crop = 0.6;
        const sx = [0, 0, w * (1 - crop), w * 0.2][i] ?? 0;
        const sy = [0, h * (1 - crop), 0, h * 0.2][i] ?? 0;
        ctx.drawImage(img, sx, sy, w * crop, h * crop, 0, 0, SIZE, SIZE);
      });
      ready = true;
    };
    img.onerror = () => (ready = false);
    img.src = src;
    return () => {
      cancelled = true;
    };
  });
</script>

<div class="ambient" class:ready style:--intensity={intensity} aria-hidden="true">
  {#each LAYERS as i (i)}
    <canvas class="blob b{i}" width={SIZE} height={SIZE} bind:this={canvases[i]}></canvas>
  {/each}
  <div class="scrim"></div>
</div>

<style>
  .ambient {
    position: absolute;
    inset: 0;
    overflow: hidden;
    opacity: 0;
    transition: opacity 900ms var(--ease-out);
  }
  .ambient.ready {
    opacity: calc(var(--intensity) * var(--np-ambient, 1));
  }
  .blob {
    position: absolute;
    width: 95vmax;
    height: 95vmax;
    image-rendering: auto;
    opacity: 0.85;
    /* Static mask: soft edges without a blur filter. */
    mask-image: radial-gradient(closest-side, #000 25%, transparent 100%);
    will-change: transform;
  }
  .b0 {
    inset: -10%;
    width: 120%;
    height: 120%;
    opacity: 0.75;
    mask-image: none;
    animation: none;
    transform: scale(1.05);
  }
  .b1 {
    left: -25vmax;
    top: -35vmax;
    animation: drift-a 48s linear infinite;
  }
  .b2 {
    right: -30vmax;
    top: -15vmax;
    animation: drift-b 62s linear infinite;
  }
  .b3 {
    left: 5vmax;
    bottom: -50vmax;
    animation: drift-a 75s linear infinite reverse;
  }
  .scrim {
    position: absolute;
    inset: 0;
    background: var(--ambient-scrim);
  }
  @keyframes drift-a {
    from {
      transform: rotate(0deg) scale(1.15);
    }
    50% {
      transform: rotate(180deg) scale(1.35);
    }
    to {
      transform: rotate(360deg) scale(1.15);
    }
  }
  @keyframes drift-b {
    from {
      transform: rotate(360deg) scale(1.3);
    }
    50% {
      transform: rotate(180deg) scale(1.1);
    }
    to {
      transform: rotate(0deg) scale(1.3);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .blob {
      animation: none;
    }
  }
</style>
