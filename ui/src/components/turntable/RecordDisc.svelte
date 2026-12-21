<script lang="ts">
  import type { Track } from '../../lib/ipc';
  import { cleanTitle } from '../../lib/format';
  import { INNER_GROOVE_R, LABEL_R, OUTER_GROOVE_R, RECORD_R, SPINDLE, VIEW } from '../../lib/turntable-geometry';

  interface Props {
    track: Track | null;
    /** Unique prefix for SVG ids. */
    uid: string;
    /**
     * Which layer to draw. The vinyl and its grooves are perfect circles round the spindle, so
     * spinning them changes nothing but makes the GPU resample thin rings every frame, which
     * reads as the record wobbling. 'base' = vinyl + grooves (kept still), 'spin' = label,
     * cover and etched text (the parts that show rotation), 'all' = both.
     */
    part?: 'all' | 'base' | 'spin';
    /** Paused: the label artwork dims and desaturates. */
    dimmed?: boolean;
  }
  let { track, uid, part = 'all', dimmed = false }: Props = $props();

  const { x: cx, y: cy } = SPINDLE;

  // Evenly spaced grooves with a brighter gap every few rings, like track separations.
  const grooves: Array<{ r: number; band: boolean }> = [];
  {
    let i = 0;
    for (let r = OUTER_GROOVE_R + 4; r > INNER_GROOVE_R; r -= 2.15, i++) {
      grooves.push({ r: Math.round(r * 100) / 100, band: i % 11 === 7 });
    }
  }

  const ETCH_R = (LABEL_R + INNER_GROOVE_R) / 2 + 1;
  const etchPath = `M ${cx} ${cy - ETCH_R} a ${ETCH_R} ${ETCH_R} 0 1 1 -0.01 0`;

  let coverFailed = $state(false);
  const cover = $derived(track?.cover_url && !coverFailed ? track.cover_url : null);
  const title = $derived(track ? cleanTitle(track.title) : 'GROOVE/33');
  const etch = $derived.by(() => {
    const unit = track ? `${title}  ·  ${track.artists}  ·  33 1/3  ·  ` : 'groove/33  ·  33 1/3 rpm  ·  ';
    let text = unit;
    while (text.length < 96) text += unit;
    return text.slice(0, 96).toUpperCase();
  });
  const labelLines = $derived.by(() => {
    const words = title.toUpperCase().split(/\s+/);
    const lines: string[] = [];
    let line = '';
    for (const w of words) {
      if ((line + ' ' + w).trim().length > 11 && line) {
        lines.push(line);
        line = w;
      } else {
        line = (line + ' ' + w).trim();
      }
      if (lines.length === 2) break;
    }
    if (lines.length < 2 && line) lines.push(line);
    return lines.slice(0, 2).map((l) => (l.length > 12 ? `${l.slice(0, 11)}…` : l));
  });
</script>

<svg class="disc" viewBox="0 0 {VIEW.w} {VIEW.h}" aria-hidden="true" focusable="false">
  {#if part !== 'base'}
  <defs>
    <clipPath id="{uid}-label">
      <circle {cx} {cy} r={LABEL_R} />
    </clipPath>
    <path id="{uid}-etch" d={etchPath} />
  </defs>
  {/if}

  {#if part !== 'spin'}
  <circle class="vinyl" {cx} {cy} r={RECORD_R} />
  <circle class="vinyl-edge" {cx} {cy} r={RECORD_R - 1.4} />
  {#each grooves as g (g.r)}
    <circle class="groove" class:band={g.band} {cx} {cy} r={g.r} />
  {/each}
  <circle class="deadwax" {cx} {cy} r={INNER_GROOVE_R - 1} />
  {/if}

  {#if part !== 'base'}
  <text class="etch" font-size="6.4" textLength={2 * Math.PI * ETCH_R - 6} lengthAdjust="spacing">
    <textPath href="#{uid}-etch">{etch}</textPath>
  </text>

  <g class="art" class:dimmed>
  {#if cover}
    <image
      href={cover}
      x={cx - LABEL_R}
      y={cy - LABEL_R}
      width={LABEL_R * 2}
      height={LABEL_R * 2}
      preserveAspectRatio="xMidYMid slice"
      clip-path="url(#{uid}-label)"
      onerror={() => (coverFailed = true)}
    />
    <circle class="label-ring" {cx} {cy} r={LABEL_R - 0.5} />
    <circle class="label-ring inner" {cx} {cy} r={LABEL_R * 0.36} />
  {:else}
    <!-- Fallback label: Groove/33 house label (blank record, or a track without a cover). -->
    <circle class="label" {cx} {cy} r={LABEL_R} />
    <circle class="label-ring dark" {cx} {cy} r={LABEL_R - 6} />
    {#each labelLines as line, i (i)}
      <text class="label-text" x={cx} y={cy - 26 - (labelLines.length - 1 - i) * 13} text-anchor="middle">{line}</text>
    {/each}
    <text class="label-small" x={cx} y={cy + 30} text-anchor="middle">33⅓ RPM</text>
    {#if track}<text class="label-brand" x={cx} y={cy + 44} text-anchor="middle">GROOVE/33</text>{/if}
  {/if}
  </g>
  <circle class="hole" {cx} {cy} r="4.6" />
  {/if}
</svg>

<style>
  .disc {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .vinyl {
    fill: var(--tt-record);
  }
  .vinyl-edge {
    fill: none;
    stroke: var(--tt-record-edge);
    stroke-width: 2.4;
  }
  .groove {
    fill: none;
    stroke: var(--tt-groove);
    stroke-width: 0.75;
  }
  .groove.band {
    stroke: var(--tt-groove-band);
    stroke-width: 1.4;
  }
  .deadwax {
    fill: var(--tt-deadwax);
  }
  .etch {
    fill: var(--tt-etch);
    font-family: var(--font-pixel);
    letter-spacing: 0.4px;
  }
  .label {
    fill: var(--tt-label);
  }
  .label-ring {
    fill: none;
    stroke: rgba(0, 0, 0, 0.28);
    stroke-width: 1;
  }
  .label-ring.inner {
    stroke: rgba(255, 255, 255, 0.35);
  }
  .label-ring.dark {
    stroke: var(--tt-label-fg);
    stroke-opacity: 0.25;
  }
  .label-text {
    fill: var(--tt-label-fg);
    font-family: var(--font-pixel);
    font-size: 11px;
  }
  .label-small {
    fill: var(--tt-label-fg);
    fill-opacity: 0.6;
    font-family: var(--font-sans);
    font-size: 7px;
    font-weight: 600;
    letter-spacing: 1.5px;
  }
  .label-brand {
    fill: var(--tt-label-fg);
    fill-opacity: 0.75;
    font-family: var(--font-pixel);
    font-size: 7px;
    letter-spacing: 0.5px;
  }
  /* Paused: the artwork dims and loses most of its colour; eases back on play. */
  .art {
    transition: filter var(--dur-4, 420ms) var(--ease-out, ease-out);
  }
  .art.dimmed {
    filter: saturate(0.3) brightness(0.72);
  }
  :global([data-motion='reduced']) .art {
    transition: none;
  }
  .hole {
    fill: var(--tt-plinth-bottom);
  }
</style>
