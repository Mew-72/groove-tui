<script lang="ts">
  /**
   * Decorative poster pieces drawn behind the turntable, positioned in the turntable's own
   * coordinates (a box with the artwork's 640:560 aspect, contain-fitted and centred in its
   * cell exactly like TurntableStage places the turntable).
   *
   *  - layer "under" (behind the giant title): the cover glow and the round colour disc.
   *  - layer "over" (between the giant title and the turntable): the deep colour block
   *    overlapping the art (IRIS), an outline arc (Gentle Breeze), the glass slab that frosts
   *    the giant letters (WHITE) and the thin ellipse rings with an orange micro dot.
   *
   * Every piece is a parallax layer (data-depth); colours come from the cover palette.
   */
  let { layer, enter = false }: { layer: 'under' | 'over'; enter?: boolean } = $props();
</script>

<div class="box" class:enter aria-hidden="true">
  {#if layer === 'under'}
    <div class="piece glow" data-depth="0.06"></div>
    <div class="piece disc" data-depth="0.5" style:--i={1}></div>
  {:else}
    <div class="piece block" data-depth="0.3" style:--i={0}></div>
    <div class="piece arc" data-depth="0.42" style:--i={2}></div>
    <div class="piece slab" data-depth="0.16" style:--i={1}><span class="slab-hi"></span></div>
    <div class="piece rings" data-depth="0.7" style:--i={3}>
      <span class="ring r1"></span>
      <span class="ring r2"><i class="dot"></i></span>
    </div>
  {/if}
</div>

<style>
  /* Contain-fit the artwork aspect in the (size-container) cell, centred, no transform. */
  .box {
    position: absolute;
    inset: 0;
    margin: auto;
    width: min(100cqw, calc(100cqh * 640 / 560));
    height: min(100cqh, calc(100cqw * 560 / 640));
    pointer-events: none;
  }
  .piece {
    position: absolute;
    transition:
      background-color var(--poster-fade, 0.6s),
      border-color var(--poster-fade, 0.6s),
      opacity var(--poster-fade, 0.6s);
  }

  /* Cover glow behind the record (Blue Flax: the object glows on black). */
  .glow {
    left: -18%;
    top: -12%;
    width: 118%;
    height: 124%;
    background: radial-gradient(closest-side, var(--art-glow), transparent 72%);
    opacity: var(--np-glow-strength, 0.6);
  }
  /* Round colour disc behind the tonearm, peeking above the plinth (Gentle Breeze). */
  .disc {
    left: 62%;
    top: -22%;
    width: 50%;
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--art-accent2);
  }
  /* Deep colour block overlapping the art, bottom left (IRIS). */
  .block {
    left: -8%;
    top: 50%;
    width: 46%;
    height: 47%;
    background: color-mix(in oklab, var(--art-accent) var(--np-block-mix, 90%), var(--np-paper));
  }
  /* Outline arc, bottom right. */
  .arc {
    left: 76%;
    top: 64%;
    width: 38%;
    aspect-ratio: 1;
    border-radius: 50%;
    border: 1px solid var(--np-ring);
  }
  /* Glass slab behind the plinth, offset up-left so it frosts the giant letters (WHITE). */
  .slab {
    left: -5%;
    top: -11%;
    width: 74%;
    height: 90%;
    border-radius: clamp(14px, 4.5%, 34px);
    background: var(--np-glass);
    border: 1px solid var(--np-glass-line);
    backdrop-filter: blur(12px) saturate(1.25);
    box-shadow:
      inset 0 1px 0 var(--np-glass-hi),
      0 40px 80px -40px rgba(0, 0, 0, 0.45);
  }
  .slab-hi {
    position: absolute;
    left: 6%;
    right: 40%;
    top: 0;
    height: 1px;
    background: linear-gradient(90deg, transparent, var(--np-glass-hi), transparent);
  }
  /* Thin ellipse rings round the record, tilted; centred on the spindle (262, 282). */
  .rings {
    left: calc(262 / 640 * 100%);
    top: calc(282 / 560 * 100%);
    width: 0;
    height: 0;
  }
  .ring {
    position: absolute;
    left: 0;
    top: 0;
    border-radius: 50%;
    border: 1px solid var(--np-ring);
    translate: -50% -50%;
    rotate: -13deg;
  }
  .r1 {
    width: min(170cqw, 1500px);
    aspect-ratio: 3.4;
  }
  .r2 {
    width: min(128cqw, 1100px);
    aspect-ratio: 2.5;
  }
  /* Orange micro accent riding the inner ring. */
  .dot {
    position: absolute;
    left: 86%;
    top: 14%;
    width: 7px;
    height: 7px;
    margin: -3.5px 0 0 -3.5px;
    border-radius: 50%;
    background: var(--led);
  }

  /* Hero entrance: each piece settles from .98 as one block, staggered. */
  .enter .piece:not(.glow) {
    animation: settle 900ms var(--ease-out) both;
    animation-delay: calc(var(--i, 0) * 70ms + 120ms);
  }
  .enter .glow {
    animation: fade 1100ms var(--ease-out) both;
  }
  @keyframes settle {
    from {
      opacity: 0;
      scale: 0.98;
    }
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  :global([data-motion='reduced']) .enter .piece {
    animation: none;
  }
</style>
