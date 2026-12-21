<script lang="ts">
  /**
   * The Now Playing hero: the SVG turntable set in a multi-depth poster scene. Every piece is
   * a parallax layer (`data-depth`, driven by `use:parallax` on the page root), positioned in
   * the turntable's own box (640:560) so the composition scales as one:
   *
   *   far   glow behind the deck                                      0.06
   *   mid   accent block 0.3 (under the sleeve's foot), tint discs 0.5
   *   hero  the turntable, its album sleeve, its notes, the rpm tag  -0.27 (max ~6px, counter)
   *   near  ellipse rings -0.55 (against the pointer)
   *   near  barcode and "Next up" inset under the sleeve 0.36 (wide layouts only)
   *
   * The scene box is the sleeve's room plus the turntable, no more: the sleeve stands whole
   * left of the plinth (--room = its stick-out, 422/640 of the turntable), drawn by the
   * turntable above its record: idle (arm at rest) the record slides half into it; a track
   * starting slides it out onto the platter. Every piece stays inside that box, but the
   * block, barcode and inset, which sit in the strip the page keeps free under the sleeve.
   * `compact` (the corner vinyl of the full-page lyrics) drops the sleeve and the decoration.
   * Only the label layer spins; the vinyl and grooves stay still (Turntable/RecordDisc).
   * Everything here is decorative (the deck carries the readable state), so aria-hidden.
   */
  import { cleanTitle } from '../../lib/format';
  import { turntableVisual } from '../../lib/player-ui';
  import { player } from '../../lib/stores/player.svelte';
  import { ui } from '../../lib/stores/ui.svelte';
  import type { TonearmMode } from '../../lib/turntable-math';
  import Cover from '../Cover.svelte';
  import Turntable from '../turntable/Turntable.svelte';
  import Sleeve from './Sleeve.svelte';
  import TurntableNotes from './TurntableNotes.svelte';
  import { barcode, barcodeDigits, rpmTag } from './scene';

  let { enter = false, compact = false }: { enter?: boolean; compact?: boolean } = $props();

  const track = $derived(player.track);
  const visual = $derived(turntableVisual(player.status, track !== null, player.scrubbing));
  const armMode: TonearmMode = $derived(visual.armMode);
  const progress = $derived(player.scrubPreview !== null && player.duration > 0 ? player.scrubPreview / player.duration : player.progress());
  const tucked = $derived(armMode === 'rest');
  const seed = $derived(track?.id ?? 'groove33');
  const bars = $derived(barcode(seed));
  const digits = $derived(barcodeDigits(seed));
  const next = $derived(player.queue[0] ?? null);
  const key = $derived(track?.id ?? '__blank');
</script>

{#snippet sleeveSnippet()}<Sleeve {track} />{/snippet}
{#snippet notesSnippet()}<TurntableNotes {enter} />{/snippet}

<div class="scene" class:enter class:compact aria-hidden="true">
  <div class="box">
    <!-- far: the cover's glow behind the deck -->
    <div class="layer" data-depth="0.06"><div class="piece glow"></div></div>

    {#if !compact}
      <!-- mid: IRIS colour block under the sleeve's foot, Gentle Breeze tint discs -->
      <div class="layer" data-depth="0.3"><div class="piece block" style:--i={0}><span class="block-mark pixel">33</span></div></div>
      <div class="layer" data-depth="0.5">
        <div class="piece disc" style:--i={1}></div>
        <div class="piece disc-sm" style:--i={2}></div>
      </div>
    {/if}

    <!-- hero: the turntable, a little against the pointer so it sits in the scene -->
    <div class="layer deck-layer" data-depth="-0.27">
      <Turntable
        {track}
        spinning={visual.spinning}
        dimmed={visual.dimmed}
        loading={player.loading}
        {armMode}
        {progress}
        {tucked}
        reducedMotion={ui.reducedMotion}
        sleeve={compact ? undefined : sleeveSnippet}
        overlay={notesSnippet}
      />
      {#if !compact}
        <!-- The live rpm tag hangs off the vinyl's rim (lower right, clear of the arm). -->
        <svg class="leader" viewBox="0 0 640 560" focusable="false"><path d="M370 470 L378 503" /></svg>
        <span class="tag" class:live={visual.spinning}>{rpmTag(visual.spinning)}</span>
      {/if}
    </div>

    {#if !compact}
      <!-- near: ellipse rings round the platter; they re-seat on a track change -->
      <div class="layer" data-depth="-0.55">
        {#key key}
          <div class="piece rings" class:reseat={!enter} style:--i={3}>
            <span class="ring r1"></span>
            <span class="ring r2"><i class="dot"></i></span>
          </div>
        {/key}
      </div>

      <!-- near: Next up inset and barcode, in the strip under the sleeve -->
      <div class="layer" data-depth="0.36">
        <div class="piece inset detail" style:--i={5}>
          <span class="inset-art">
            {#if next}
              <Cover url={next.cover_url} cssPx={48}><span class="inset-fb pixel">33</span></Cover>
            {:else}
              <span class="inset-fb pixel">33</span>
            {/if}
          </span>
          <span class="inset-text">
            <span class="micro">Next up</span>
            <span class="inset-title">{next ? cleanTitle(next.title) : 'Queue is empty'}</span>
          </span>
        </div>
        <div class="piece code detail" style:--i={6}>
          <span class="bars">
            {#each bars as b, i (i)}<i style:width="{b.w}px" style:margin-right="{b.gap}px"></i>{/each}
          </span>
          <span class="digits">{digits}</span>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  /*
   * The scene fills its grid cell, which the page sizes to exactly (1 + --room) x 0.875 turntable
   * widths, so the box below lands on the cell's right part at full size. --room is the sleeve's
   * stick-out left of the plinth (422 of 640 viewBox units).
   */
  .scene {
    container: scene / size;
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 0;
    pointer-events: none;
    --room: var(--scene-room, 0.659375);
  }
  .scene.compact {
    --room: 0;
  }
  /* The turntable box: 640:560, contain-fitted with the room on its left, centred as a pair. */
  .box {
    --W: min(calc(100cqw / (1 + var(--room))), calc(100cqh * 640 / 560));
    position: absolute;
    width: var(--W);
    height: calc(var(--W) * 0.875);
    top: calc((100cqh - var(--W) * 0.875) / 2);
    left: calc((100cqw - var(--W) * (1 + var(--room))) / 2 + var(--W) * var(--room));
  }
  .layer {
    position: absolute;
    inset: 0;
  }
  .deck-layer {
    /* Playback is never driven from here; only the printed controls keep their tooltips. */
    pointer-events: none;
  }
  .piece {
    position: absolute;
    transition:
      background-color var(--poster-fade, 0.6s),
      border-color var(--poster-fade, 0.6s);
  }

  /* ---------- far / mid ---------- */
  .glow {
    left: -12%;
    top: -8%;
    width: 124%;
    height: 116%;
    background: radial-gradient(closest-side, var(--art-glow), transparent 72%);
    opacity: var(--np-glow-strength, 0.6);
  }
  /* A small deep colour block under the sleeve's foot: it shows below the sleeve, left of the
     plinth, and ends inside the strip the page keeps under the scene (x -18..1.5%, y 91..106%). */
  .block {
    left: -18%;
    top: 84%;
    width: 30%;
    height: 22%;
    background: color-mix(in oklab, var(--art-accent) var(--np-block-mix, 90%), var(--np-paper));
  }
  .block-mark {
    position: absolute;
    left: 8px;
    bottom: 5px;
    font-size: clamp(10px, calc(var(--W) * 0.028), 18px);
    color: color-mix(in oklab, var(--art-accent) 40%, var(--art-paper, var(--bg)));
  }
  /* A tint disc behind the cue lever, showing as a crescent right of the plinth (x 98..104%,
     inside the gap the page keeps before the deck), and a small bead under the plinth's foot
     (y 97..102%), clear of the floating transport. Neither reaches the giant title's band. */
  .disc {
    left: 86%;
    top: 22%;
    width: 18%;
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--art-accent2);
  }
  .disc-sm {
    left: 64%;
    top: 94%;
    width: 7%;
    aspect-ratio: 1;
    border-radius: 50%;
    background: color-mix(in oklab, var(--art-accent2) 70%, var(--art-accent));
  }

  /* ---------- the rpm tag on the vinyl's rim ---------- */
  .leader {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .leader path {
    fill: none;
    stroke: var(--led);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
    opacity: 0.8;
  }
  /* Left edge at x 372, top at y 503 (viewBox): between the rim and the printed line, left of
     the pitch note and the floating transport. */
  .tag {
    position: absolute;
    left: calc(372 / 640 * 100%);
    top: calc(503 / 560 * 100%);
    padding: 0.25em 0.6em;
    border-radius: 999px;
    background: rgba(8, 8, 10, 0.55);
    font-size: clamp(7.5px, calc(var(--W) * 0.0145), 11px);
    line-height: 1.2;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    color: rgba(255, 255, 255, 0.72);
    transition: color var(--dur-3) var(--ease-out);
  }
  .tag.live {
    color: var(--led);
  }

  /* ---------- near ---------- */
  /* Thin ellipse rings round the platter, tilted; centred on the spindle (262, 282). r1 spans
     x -25%..107% of the turntable, r2 -14%..96%: inside the sleeve's room on the left and no
     further right than the gap before the deck. */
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
    width: calc(var(--W) * 1.32);
    aspect-ratio: 3.4;
  }
  .r2 {
    width: calc(var(--W) * 1.1);
    aspect-ratio: 2.5;
  }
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
  .reseat {
    animation: reseat 1000ms var(--ease-out) 240ms backwards;
  }
  @keyframes reseat {
    from {
      opacity: 0;
      scale: 0.94;
    }
  }

  .micro {
    font-size: 10px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--np-fg-muted);
  }
  /* The strip under the scene (the page keeps 88px free there on wide layouts; elsewhere the
     page hides these with --scene-detail: none). */
  .detail {
    display: var(--scene-detail, flex);
  }
  /* Next up: the small inset square under the sleeve, from the scene's left edge. */
  .inset {
    left: calc(var(--room) * -100%);
    top: calc(100% + 18px);
    align-items: center;
    gap: 8px;
    max-width: calc(var(--W) * (var(--room) - 0.2));
  }
  /* Barcode: under the turntable's left half, right of the colour block. */
  .code {
    left: 16%;
    top: calc(100% + 22px);
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
  }
  .bars {
    display: flex;
    height: 20px;
  }
  .bars i {
    display: block;
    height: 100%;
    background: var(--fg);
  }
  .bars i:nth-child(7n) {
    background: var(--led);
  }
  .digits {
    font-size: 9.5px;
    letter-spacing: 0.14em;
    font-variant-numeric: tabular-nums;
    color: var(--np-fg-muted);
  }
  .inset-art {
    flex: none;
    width: 40px;
    aspect-ratio: 1;
    overflow: hidden;
    background: var(--art-accent2);
    box-shadow: 0 0 0 1px color-mix(in oklab, var(--fg) 30%, transparent);
  }
  .inset-art :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .inset-fb {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    font-size: 12px;
    color: var(--art-accent);
  }
  .inset-text {
    display: grid;
    min-width: 0;
    gap: 1px;
  }
  .inset-title {
    font-size: 12px;
    color: var(--fg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Small scene: the tag and leader would be unreadable. */
  @container scene (height < 220px) {
    .tag,
    .leader {
      display: none;
    }
  }

  /* ---------- entrance (once per app load): each piece settles, staggered ---------- */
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
  :global([data-motion='reduced']) .piece {
    animation: none !important;
  }
</style>
