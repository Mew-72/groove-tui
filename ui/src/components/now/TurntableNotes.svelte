<script lang="ts">
  /**
   * Blue Flax annotations over the turntable: thin 1px boxes with corner squares and hairline
   * connectors pointing at real parts (platter rim, tonearm pivot, pitch slider, lead-in
   * groove), each with a tiny live note. Laid out in the artwork's own viewBox (640 x 560),
   * contain-fitted in the slot exactly like the turntable itself, so the lines land on the
   * parts at every size. Boxes sit only on free plinth (never over the record or the arm's
   * sweep). Hidden when the turntable is too small for them to be read.
   *
   * Decorative mirror of state that is also shown elsewhere (time on the scrubber), so the
   * whole layer is aria-hidden.
   */
  import { formatTime } from '../../lib/format';
  import { turntableVisual } from '../../lib/player-ui';
  import { player } from '../../lib/stores/player.svelte';
  import { PLATTER_RPM } from '../../lib/turntable-math';

  let { enter = false }: { enter?: boolean } = $props();

  const visual = $derived(turntableVisual(player.status, player.track !== null, player.scrubbing));
  const pos = $derived(player.scrubPreview ?? player.position());
  const pct = $derived(player.duration > 0 ? Math.round(Math.min(1, Math.max(0, pos / player.duration)) * 100) : 0);
  const loading = $derived(player.loading);
  const arm = $derived(
    visual.armMode === 'play' ? `On groove · ${pct}%` : visual.armMode === 'cue' ? (loading ? 'Cueing' : `Lifted · ${pct}%`) : 'At rest',
  );
  const rpm = $derived(visual.spinning ? PLATTER_RPM : 0);
  const time = $derived(player.track ? formatTime(pos) : '--:--');

  /** Box geometry in viewBox units. */
  const P = (x: number, y: number, w: number, h: number) =>
    `left:${((x / 640) * 100).toFixed(3)}%;top:${((y / 560) * 100).toFixed(3)}%;width:${((w / 640) * 100).toFixed(3)}%;height:${((h / 560) * 100).toFixed(3)}%`;
</script>

<div class="notes" class:enter class:live={visual.spinning} class:loading aria-hidden="true">
  <div class="fit">
    <svg class="wires" viewBox="0 0 640 560" focusable="false">
      <!-- platter rim -->
      <path d="M146 40 V78" />
      <circle class="target" cx="146" cy="81" r="3.4" />
      <!-- tonearm pivot -->
      <path d="M380 26 L406 52 H498 L517 64" />
      <circle class="target" cx="520" cy="66" r="3.4" />
      <!-- pitch knob -->
      <path d="M570 472 H586 L596 416" />
      <circle class="target" cx="597" cy="412" r="3.4" />
      <!-- lead-in groove -->
      <path d="M108 500 L115 432" />
      <circle class="target" cx="116" cy="428" r="3.4" />
    </svg>

    <div class="note" style={P(78, 12, 136, 28)} style:--i={0}>
      <i class="c tl"></i><i class="c tr"></i><i class="c bl"></i><i class="c br"></i>
      <span class="k">Platter<b class="led"></b></span>
      <span class="v">{rpm} rpm · sel 33⅓</span>
    </div>
    <div class="note" style={P(236, 12, 144, 28)} style:--i={1}>
      <i class="c tl"></i><i class="c tr"></i><i class="c bl"></i><i class="c br"></i>
      <span class="k">Tonearm</span>
      <span class="v">{arm}</span>
    </div>
    <div class="note" style={P(480, 446, 90, 52)} style:--i={2}>
      <i class="c tl"></i><i class="c tr"></i><i class="c bl"></i><i class="c br"></i>
      <span class="k">Pitch</span>
      <span class="v">±0.0 %</span>
      <span class="v dim">33 ■ 45 □</span>
    </div>
    <!-- Below the record, right of the strobe, clear of the sleeve's edge (x <= 30). -->
    <div class="note" style={P(70, 500, 84, 28)} style:--i={3}>
      <i class="c tl"></i><i class="c tr"></i><i class="c bl"></i><i class="c br"></i>
      <span class="k">Elapsed</span>
      <span class="v">{time}</span>
    </div>
  </div>
</div>

<style>
  .notes {
    position: absolute;
    inset: 0;
    pointer-events: none;
    container-type: size;
  }
  /* Same contain-fit as the turntable over this slot. */
  .fit {
    position: absolute;
    inset: 0;
    margin: auto;
    width: min(100cqw, calc(100cqh * 640 / 560));
    height: min(100cqh, calc(100cqw * 560 / 640));
    --hair: rgba(255, 255, 255, 0.62);
    font-size: clamp(7.5px, calc(min(100cqw, 100cqh * 640 / 560) * 0.0145), 11px);
  }
  .wires {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .wires path {
    fill: none;
    stroke: var(--hair);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
  .target {
    fill: none;
    stroke: var(--led);
    stroke-width: 1.2;
    vector-effect: non-scaling-stroke;
  }
  .note {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 0.15em;
    padding: 0 0.7em;
    border: 1px solid var(--hair);
    background: rgba(8, 8, 10, 0.5);
    color: rgba(255, 255, 255, 0.9);
    line-height: 1.15;
    white-space: nowrap;
  }
  .c {
    position: absolute;
    width: 3px;
    height: 3px;
    background: #fff;
  }
  .tl {
    left: -1px;
    top: -1px;
  }
  .tr {
    right: -1px;
    top: -1px;
  }
  .bl {
    left: -1px;
    bottom: -1px;
  }
  .br {
    right: -1px;
    bottom: -1px;
  }
  .k {
    display: flex;
    align-items: center;
    gap: 0.5em;
    font-weight: 500;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    font-size: 0.86em;
    opacity: 0.72;
  }
  .v {
    font-weight: 500;
    letter-spacing: 0.04em;
    font-variant-numeric: tabular-nums;
    text-overflow: ellipsis;
    overflow: hidden;
  }
  .v.dim {
    opacity: 0.6;
  }
  .led {
    width: 0.55em;
    height: 0.55em;
    border-radius: 50%;
    background: var(--led);
    opacity: 0.25;
    transition: opacity var(--dur-3) var(--ease-out);
  }
  .live .led {
    opacity: 1;
  }
  .loading .led {
    animation: blink 0.9s steps(2, jump-none) infinite;
  }
  @keyframes blink {
    0% {
      opacity: 1;
    }
    100% {
      opacity: 0.15;
    }
  }

  /* Too small to read: the turntable stands alone. */
  @container (width < 340px) or (height < 297px) {
    .fit {
      display: none;
    }
  }

  /* Hero entrance: the notes arrive after the record, one by one. */
  .enter .note,
  .enter .wires {
    animation: fade-in 520ms var(--ease-out) both;
    animation-delay: calc(var(--i, 0) * 60ms + 720ms);
  }
  .enter .wires {
    animation-delay: 680ms;
  }
  @keyframes fade-in {
    from {
      opacity: 0;
    }
  }
  :global([data-motion='reduced']) .enter .note,
  :global([data-motion='reduced']) .enter .wires,
  :global([data-motion='reduced']) .loading .led {
    animation: none;
  }
</style>
