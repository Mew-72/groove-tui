<script lang="ts">
  import { cubicIn, cubicOut } from 'svelte/easing';
  import type { Track } from '../../lib/ipc';
  import {
    PlatterMotor,
    stepTonearm,
    stylusPoint,
    tonearmSettled,
    tonearmTarget,
    type TonearmMode,
    type TonearmState,
  } from '../../lib/turntable-math';
  import {
    ARM_LENGTH,
    LABEL_R,
    originOf,
    PIVOT,
    PLATTER_R,
    RECORD_R,
    REST_ANGLE,
    SPINDLE,
    TONEARM_GEOMETRY,
    VIEW,
  } from '../../lib/turntable-geometry';
  import type { Snippet } from 'svelte';
  import RecordDisc from './RecordDisc.svelte';
  import { SWAP_DX, TUCK_DX, pctX } from './sleeve';

  interface Props {
    track: Track | null;
    /** Motor on (playing). The platter eases in/out. */
    spinning: boolean;
    armMode: TonearmMode;
    /** Playback progress 0..1; the arm follows it. */
    progress: number;
    /** Paused with a record on: the label artwork dims and desaturates. */
    dimmed?: boolean;
    /** A song is being fetched: the speed LED blinks. */
    loading?: boolean;
    reducedMotion?: boolean;
    /**
     * Idle (arm at rest): the record slides half into the sleeve. Only meaningful with a
     * `sleeve`; without one the record stays on the platter.
     */
    tucked?: boolean;
    /** The album sleeve, drawn above the record (so the record tucks into it), below the arm. */
    sleeve?: Snippet;
    /** Annotations drawn above everything, in the same box. */
    overlay?: Snippet;
  }
  let {
    track,
    spinning,
    armMode,
    progress,
    dimmed = false,
    loading = false,
    reducedMotion = false,
    tucked = false,
    sleeve,
    overlay,
  }: Props = $props();
  const tuck = $derived(tucked && sleeve !== undefined);
  const tuckPct = pctX(TUCK_DX);
  const swapPct = pctX(SWAP_DX);

  const uid = $props.id();
  const { x: cx, y: cy } = SPINDLE;
  const spindleOrigin = originOf(SPINDLE);
  const pivotOrigin = originOf(PIVOT);
  const vb = `0 0 ${VIEW.w} ${VIEW.h}`;

  // ---- static artwork data --------------------------------------------------------------
  const strobeOuter = Array.from({ length: 120 }, (_, i) => i * 3);
  const strobeInner = Array.from({ length: 108 }, (_, i) => i * (360 / 108));
  const rest = stylusPoint({ ...TONEARM_GEOMETRY, armLength: ARM_LENGTH * 0.66 }, REST_ANGLE);
  const stylus = { x: PIVOT.x, y: PIVOT.y + ARM_LENGTH };

  /** Annular sector between angles (degrees, clockwise from +x). */
  function sector(a0: number, a1: number, r0 = LABEL_R + 4, r1 = RECORD_R - 3): string {
    const p = (r: number, a: number) => {
      const rad = (a * Math.PI) / 180;
      return `${(cx + r * Math.cos(rad)).toFixed(2)} ${(cy + r * Math.sin(rad)).toFixed(2)}`;
    };
    return `M${p(r0, a0)} L${p(r1, a0)} A${r1} ${r1} 0 0 1 ${p(r1, a1)} L${p(r0, a1)} A${r0} ${r0} 0 0 0 ${p(r0, a0)}Z`;
  }

  // ---- motion -----------------------------------------------------------------------------
  const motor = new PlatterMotor(typeof performance !== 'undefined' ? performance.now() : 0);
  let arm: TonearmState = { angle: REST_ANGLE, lift: 0 };
  let armEl: HTMLDivElement | undefined = $state();
  let shadowEl: HTMLDivElement | undefined = $state();
  const spinners = new Set<HTMLElement>();
  let currentAngle = 0;
  let raf = 0;
  let last = 0;

  function spin(node: HTMLElement) {
    spinners.add(node);
    node.style.transform = `rotate(${currentAngle}deg)`;
    return {
      destroy() {
        spinners.delete(node);
      },
    };
  }

  function writeArm() {
    const a = arm.angle.toFixed(3);
    if (armEl) armEl.style.transform = `rotate(${a}deg) scale(${(1 + arm.lift * 0.022).toFixed(4)})`;
    if (shadowEl) {
      shadowEl.style.transform = `translate(${(0.4 + arm.lift * 1.5).toFixed(3)}%, ${(0.7 + arm.lift * 2.4).toFixed(3)}%) rotate(${a}deg)`;
      shadowEl.style.opacity = (0.5 - arm.lift * 0.22).toFixed(3);
    }
  }

  function frame(t: number) {
    raf = 0;
    const dt = t - last;
    last = t;

    currentAngle = motor.displayAngle(t);
    const transform = `rotate(${currentAngle.toFixed(3)}deg)`;
    for (const el of spinners) el.style.transform = transform;

    const target = tonearmTarget(TONEARM_GEOMETRY, armMode, progress);
    arm = reducedMotion ? { angle: target.angle, lift: target.lift ? 1 : 0 } : stepTonearm(arm, target, dt);
    writeArm();

    const busy = motor.isMoving(t) || !tonearmSettled(arm, target) || armMode === 'play';
    if (busy && typeof document !== 'undefined' && !document.hidden) raf = requestAnimationFrame(frame);
  }

  function wake() {
    if (raf || typeof requestAnimationFrame === 'undefined') return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  }

  $effect(() => {
    const now = performance.now();
    if (reducedMotion) motor.setSpeedImmediately(0, now);
    else motor.setRunning(spinning, now);
    wake();
  });

  $effect(() => {
    // Any change in what the arm should do restarts the loop if it was idle.
    void armMode;
    void progress;
    void track?.id;
    wake();
  });

  $effect(() => {
    writeArm();
    const onVisible = () => wake();
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      document.removeEventListener('visibilitychange', onVisible);
      cancelAnimationFrame(raf);
      raf = 0;
    };
  });

  // ---- record swap transitions (transform + opacity only) ----------------------------
  function recordOut(_node: Element) {
    // With a sleeve: the old record slides back into it and fades once it is mostly inside.
    if (sleeve)
      return {
        duration: reducedMotion ? 0 : 620,
        easing: cubicIn,
        css: (t: number, u: number) =>
          `transform: translateX(${(u * (tuck ? swapPct : tuckPct + swapPct)).toFixed(2)}%); opacity: ${Math.min(1, t * 2.2).toFixed(3)}`,
      };
    return {
      duration: reducedMotion ? 0 : 560,
      easing: cubicIn,
      css: (t: number, u: number) =>
        `transform: translate(${(-u * 46).toFixed(2)}%, ${(-u * 8).toFixed(2)}%) rotate(${(-u * 10).toFixed(2)}deg); opacity: ${t.toFixed(3)}`,
    };
  }
  function recordIn(_node: Element) {
    // With a sleeve: the new record comes out of it (from fully inside to the platter).
    if (sleeve)
      return {
        delay: reducedMotion ? 0 : 320,
        duration: reducedMotion ? 0 : 900,
        easing: cubicOut,
        css: (t: number, u: number) =>
          `transform: translateX(${(u * (tuck ? swapPct : tuckPct + swapPct)).toFixed(2)}%); opacity: ${Math.min(1, t * 4).toFixed(3)}`,
      };
    return {
      delay: reducedMotion ? 0 : 280,
      duration: reducedMotion ? 0 : 700,
      easing: cubicOut,
      css: (t: number, u: number) =>
        `transform: translateY(${(-u * 9).toFixed(2)}%) scale(${(1 + u * 0.085).toFixed(4)}); opacity: ${Math.min(1, t * 1.8).toFixed(3)}`,
    };
  }

  const recordKey = $derived(track?.id ?? '__blank');
</script>

<div class="tt" class:spinning class:loading class:powered={track !== null} style:--spindle-origin={spindleOrigin} style:--pivot-origin={pivotOrigin}>
  <!-- 1. Base: plinth, controls, arm base -->
  <svg class="layer" viewBox={vb} aria-hidden="true" focusable="false">
    <defs>
      <linearGradient id="{uid}-plinth" x1="0" y1="0" x2="0.3" y2="1">
        <stop offset="0" class="c-plinth-top" />
        <stop offset="1" class="c-plinth-bottom" />
      </linearGradient>
      <radialGradient id="{uid}-metal" cx="0.35" cy="0.3" r="0.85">
        <stop offset="0" class="c-metal" />
        <stop offset="0.55" class="c-metal-mid" />
        <stop offset="1" class="c-metal-dark" />
      </radialGradient>
      <filter id="{uid}-soft" x="-20%" y="-20%" width="140%" height="140%">
        <feGaussianBlur stdDeviation="9" />
      </filter>
    </defs>

    <rect class="drop" x="18" y="22" width="604" height="532" rx="30" filter="url(#{uid}-soft)" />
    <rect x="10" y="8" width="620" height="536" rx="30" fill="url(#{uid}-plinth)" />
    <rect class="edge" x="10.75" y="8.75" width="618.5" height="534.5" rx="29.25" />
    <circle class="well" {cx} cy={cy + 6} r={PLATTER_R + 4} filter="url(#{uid}-soft)" />

    <!-- power knob -->
    <g transform="translate(46 46)">
      <circle r="17" fill="url(#{uid}-metal)" />
      <circle r="11.5" class="ctrl" />
      <rect x="-1.2" y="-10" width="2.4" height="6" rx="1" class="print-fill" />
    </g>

    <!-- speed selector: 33 is the selected (pressed, lit) speed; 45 is shown released -->
    <g transform="translate(404 18)">
      <g class="hint">
        <title>Speed: 33⅓ RPM (selected)</title>
        <rect width="38" height="16" rx="3" class="ctrl key on" />
        <rect x="6" y="12.2" width="26" height="1.6" rx="0.8" class="key-bar" />
        <text x="19" y="10.5" class="print key-text on" text-anchor="middle">33</text>
        <circle cx="46" cy="8" r="2.6" class="led-off" />
        <circle cx="46" cy="8" r="2.6" class="led" />
      </g>
      <g class="hint">
        <title>Speed: 45 RPM (for singles; not used by streamed tracks)</title>
        <rect x="56" width="38" height="16" rx="3" class="ctrl key" />
        <text x="75" y="11.5" class="print key-text" text-anchor="middle">45</text>
        <circle cx="102" cy="8" r="2.6" class="led-off" />
      </g>
      <text x="47" y="27" class="print tiny" text-anchor="middle">RPM</text>
    </g>

    <!-- strobe light -->
    <g transform="translate(46 508)">
      <circle r="14" class="ctrl" />
      <circle r="6.5" class="strobe-off" />
      <circle r="6.5" class="strobe-on" />
    </g>

    <!-- pitch slider (labelled like the real control; locked at 0 = normal speed) -->
    <g class="hint">
      <title>Pitch: 0% (locked at normal speed)</title>
      <rect x="576" y="276" width="52" height="244" fill="transparent" />
      <text x="597.5" y="288" class="print tiny" text-anchor="middle">PITCH</text>
      <rect x="593" y="296" width="9" height="216" rx="4.5" class="ctrl" />
      {#each [0, 1, 2, 3, 4, 5, 6, 7, 8] as i (i)}
        <rect x="607" y={306 + i * 24} width={i === 4 ? 12 : 7} height="1.4" class="print-fill" />
      {/each}
      <text x="622" y="309.5" class="print tiny" text-anchor="middle">+</text>
      <text x="622" y="501.5" class="print tiny" text-anchor="middle">−</text>
      <rect x="583" y="396" width="29" height="16" rx="3" fill="url(#{uid}-metal)" />
      <rect x="583" y="403.3" width="29" height="1.4" class="ctrl" />
    </g>

    <!-- cue lever -->
    <rect x="598" y="150" width="14" height="44" rx="3" class="ctrl" />
    <rect x="601" y="156" width="8" height="12" rx="2" fill="url(#{uid}-metal)" />

    <!-- tonearm base and rest -->
    <circle cx={PIVOT.x} cy={PIVOT.y} r="46" class="ctrl" />
    <circle cx={PIVOT.x} cy={PIVOT.y} r="36" fill="url(#{uid}-metal)" />
    <circle cx={PIVOT.x} cy={PIVOT.y} r="27" class="ring" />
    <circle cx={rest.x} cy={rest.y} r="10" class="ctrl" />
    <path d="M{rest.x - 6} {rest.y - 3} q6 8 12 0" class="rest-cradle" />

    <text x={cx} y="536" class="print small" text-anchor="middle">DIRECT DRIVE · QUARTZ LOCK · GRV-33</text>
  </svg>

  <!-- 2. Platter (still: it is a circle) and its strobe dots (rotate) -->
  <svg class="layer" viewBox={vb} aria-hidden="true" focusable="false">
    <circle class="platter" {cx} {cy} r={PLATTER_R} />
    <circle class="platter-hi" {cx} {cy} r={PLATTER_R - 0.8} />
  </svg>
  <div class="layer spin" use:spin>
    <svg viewBox={vb} aria-hidden="true" focusable="false">
      {#each strobeOuter as a (a)}
        <rect class="dot" x={cx - 1.5} y={cy - PLATTER_R + 3} width="3" height="5" transform="rotate({a} {cx} {cy})" />
      {/each}
      {#each strobeInner as a (a)}
        <rect class="dot dim" x={cx - 1.4} y={cy - PLATTER_R + 11} width="2.8" height="4" transform="rotate({a} {cx} {cy})" />
      {/each}
    </svg>
  </div>

  <!-- 3. Record + static sheen; swapped with an animation on track change. The slide wrapper
       carries the tuck (idle: half inside the sleeve), so the spin and swap stay separate. -->
  <div class="layer slide" class:tuck style:--tuck="{tuckPct.toFixed(3)}%">
  {#key recordKey}
    <div class="layer record-wrap" in:recordIn out:recordOut>
      <!-- Vinyl + grooves are perfect circles: drawn still, so thin rings are never resampled. -->
      <div class="layer">
        <RecordDisc {track} uid="{uid}-{recordKey}-base" part="base" />
      </div>
      <div class="layer spin" use:spin>
        <RecordDisc {track} uid="{uid}-{recordKey}" part="spin" {dimmed} />
      </div>
      <svg class="layer" viewBox={vb} aria-hidden="true" focusable="false">
        <defs>
          <radialGradient id="{uid}-{recordKey}-sheen" gradientUnits="userSpaceOnUse" {cx} {cy} r={RECORD_R}>
            <stop offset="0.3" class="c-sheen" stop-opacity="0" />
            <stop offset="0.72" class="c-sheen" stop-opacity="1" />
            <stop offset="1" class="c-sheen" stop-opacity="0.35" />
          </radialGradient>
          <radialGradient id="{uid}-{recordKey}-shade" gradientUnits="userSpaceOnUse" {cx} {cy} r={RECORD_R}>
            <stop offset="0.3" class="c-sheen-dark" stop-opacity="0" />
            <stop offset="0.8" class="c-sheen-dark" stop-opacity="1" />
          </radialGradient>
          <filter id="{uid}-{recordKey}-blur" x="-10%" y="-10%" width="120%" height="120%">
            <feGaussianBlur stdDeviation="11" />
          </filter>
          <clipPath id="{uid}-{recordKey}-clip">
            <circle {cx} {cy} r={RECORD_R - 1} />
          </clipPath>
        </defs>
        <g clip-path="url(#{uid}-{recordKey}-clip)">
          <g filter="url(#{uid}-{recordKey}-blur)">
            <path d={sector(-128, -96)} fill="url(#{uid}-{recordKey}-sheen)" />
            <path d={sector(52, 84)} fill="url(#{uid}-{recordKey}-sheen)" />
            <path d={sector(-40, 2)} fill="url(#{uid}-{recordKey}-shade)" />
            <path d={sector(140, 182)} fill="url(#{uid}-{recordKey}-shade)" />
          </g>
        </g>
      </svg>
    </div>
  {/key}
  </div>

  <!-- 3b. Sleeve: above the record so the record tucks into it -->
  {#if sleeve}
    <div class="layer sleeve-layer">{@render sleeve()}</div>
  {/if}

  <!-- 4. Spindle -->
  <svg class="layer" viewBox={vb} aria-hidden="true" focusable="false">
    <circle {cx} {cy} r="5.6" fill="url(#{uid}-metal)" />
    <circle cx={cx - 1.4} cy={cy - 1.6} r="1.6" class="spark" />
  </svg>

  <!-- 5. Tonearm shadow, then tonearm (rotate about the pivot; lift = scale + shadow offset) -->
  <div class="layer arm shadow" bind:this={shadowEl}>
    <svg viewBox={vb} aria-hidden="true" focusable="false">
      <defs>
        <filter id="{uid}-armblur" x="-50%" y="-10%" width="200%" height="120%">
          <feGaussianBlur stdDeviation="3.2" />
        </filter>
      </defs>
      <g filter="url(#{uid}-armblur)" class="shadow-shape">
        <rect x={PIVOT.x - 17} y={PIVOT.y - 76} width="34" height="44" rx="7" />
        <rect x={PIVOT.x - 3.5} y={PIVOT.y} width="7" height={ARM_LENGTH - 52} />
        <path d="M{stylus.x - 9} {stylus.y - 42} H{stylus.x + 9} L{stylus.x + 13} {stylus.y + 6} H{stylus.x - 13} Z" />
      </g>
    </svg>
  </div>
  <div class="layer arm" bind:this={armEl}>
    <svg viewBox={vb} aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id="{uid}-tube" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" class="c-metal-dark" />
          <stop offset="0.45" class="c-metal" />
          <stop offset="1" class="c-metal-mid" />
        </linearGradient>
      </defs>
      <!-- counterweight -->
      <rect x={PIVOT.x - 17} y={PIVOT.y - 76} width="34" height="44" rx="7" fill="url(#{uid}-tube)" />
      <rect x={PIVOT.x - 17} y={PIVOT.y - 66} width="34" height="1.6" class="arm-dark" />
      <rect x={PIVOT.x - 17} y={PIVOT.y - 44} width="34" height="1.6" class="arm-dark" />
      <rect x={PIVOT.x - 6} y={PIVOT.y - 34} width="12" height="22" class="arm-dark" />
      <!-- tube -->
      <rect x={PIVOT.x - 3.6} y={PIVOT.y} width="7.2" height={ARM_LENGTH - 50} rx="3.6" fill="url(#{uid}-tube)" />
      <rect x={PIVOT.x - 5} y={PIVOT.y + ARM_LENGTH - 56} width="10" height="16" rx="2" class="arm-dark" />
      <!-- headshell, cartridge, finger lift -->
      <path
        d="M{stylus.x - 9} {stylus.y - 42} H{stylus.x + 9} L{stylus.x + 13} {stylus.y + 6} H{stylus.x - 13} Z"
        class="shell"
      />
      <path d="M{stylus.x - 10} {stylus.y - 30} L{stylus.x - 32} {stylus.y - 41}" class="finger" />
      <rect x={stylus.x - 8} y={stylus.y - 16} width="16" height="17" rx="2.5" class="cartridge" />
      <circle cx={stylus.x} cy={stylus.y} r="1.5" class="stylus" />
      <!-- bearing -->
      <circle cx={PIVOT.x} cy={PIVOT.y} r="18" fill="url(#{uid}-metal)" />
      <circle cx={PIVOT.x} cy={PIVOT.y} r="7.5" class="arm-dark" />
    </svg>
  </div>

  {#if overlay}
    <div class="layer overlay">{@render overlay()}</div>
  {/if}
</div>

<style>
  .tt {
    position: relative;
    width: 100%;
    aspect-ratio: 640 / 560;
    contain: layout style;
  }
  .layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .layer > svg,
  svg.layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .spin {
    transform-origin: var(--spindle-origin);
    will-change: transform;
  }
  .record-wrap {
    transform-origin: var(--spindle-origin);
  }
  /* Idle: the record slides half into the sleeve; a track starting slides it back out. */
  .slide {
    transition: transform 900ms var(--ease-out);
  }
  .slide.tuck {
    transform: translateX(var(--tuck));
    transition-duration: 1100ms;
  }
  :global([data-motion='reduced']) .slide {
    transition: none;
  }
  .sleeve-layer,
  .overlay {
    pointer-events: none;
  }
  .arm {
    transform-origin: var(--pivot-origin);
    will-change: transform;
  }
  .arm.shadow {
    will-change: transform, opacity;
  }

  /* gradient stops */
  .c-plinth-top {
    stop-color: var(--tt-plinth-top);
  }
  .c-plinth-bottom {
    stop-color: var(--tt-plinth-bottom);
  }
  .c-metal {
    stop-color: var(--tt-metal);
  }
  .c-metal-mid {
    stop-color: var(--tt-metal-mid);
  }
  .c-metal-dark {
    stop-color: var(--tt-metal-dark);
  }
  .c-sheen {
    stop-color: var(--tt-sheen);
  }
  .c-sheen-dark {
    stop-color: var(--tt-sheen-dark);
  }

  .drop {
    fill: var(--tt-shadow);
  }
  .edge {
    fill: none;
    stroke: var(--tt-plinth-edge);
    stroke-width: 1.5;
  }
  .well {
    fill: rgba(0, 0, 0, 0.55);
  }
  .ctrl {
    fill: var(--tt-control);
  }
  .ring {
    fill: none;
    stroke: var(--tt-metal-dark);
    stroke-width: 1.2;
  }
  .print {
    fill: var(--tt-print);
    font-family: var(--font-pixel);
    font-size: 9px;
  }
  .print.small {
    font-family: var(--font-sans);
    font-size: 8px;
    font-weight: 600;
    letter-spacing: 2px;
  }
  .print-fill {
    fill: var(--tt-print);
  }
  .rest-cradle {
    fill: none;
    stroke: var(--tt-metal-mid);
    stroke-width: 2;
    stroke-linecap: round;
  }
  .led-off,
  .strobe-off {
    fill: #3a2a24;
  }
  .led,
  .strobe-on {
    fill: var(--led);
    opacity: 0;
    transition: opacity var(--dur-3) var(--ease-out);
  }
  .strobe-on {
    fill: #ff7a3c;
  }
  /* The selected-speed LED glows faintly whenever a record is on, fully while spinning, and
     blinks while a song is being fetched. */
  .powered .led {
    opacity: 0.4;
  }
  .spinning .led,
  .spinning .strobe-on {
    opacity: 1;
  }
  .loading .led {
    animation: led-blink 0.9s steps(2, jump-none) infinite;
  }
  @keyframes led-blink {
    0% {
      opacity: 1;
    }
    100% {
      opacity: 0.15;
    }
  }
  :global([data-motion='reduced']) .loading .led {
    animation: none;
    opacity: 0.8;
  }

  /* Speed keys: the selected one reads pressed (lighter face, bright print, lit bar). */
  .key.on {
    fill: var(--tt-metal-dark);
  }
  .key-bar {
    fill: var(--led);
    opacity: 0.85;
  }
  .key-text {
    opacity: 0.55;
  }
  .key-text.on {
    fill: #fff;
    opacity: 1;
  }
  .print.tiny {
    font-size: 7px;
    letter-spacing: 0.6px;
  }
  /* Native tooltips on the printed controls; the stage itself ignores the pointer. */
  .hint {
    pointer-events: auto;
    cursor: help;
  }

  .platter {
    fill: var(--tt-platter);
  }
  .platter-hi {
    fill: none;
    stroke: var(--tt-platter-hi);
    stroke-width: 1.6;
  }
  .dot {
    fill: var(--tt-strobe);
  }
  .dot.dim {
    opacity: 0.6;
  }
  .spark {
    fill: #fff;
    opacity: 0.7;
  }

  .shadow-shape {
    fill: #000;
  }
  .arm-dark {
    fill: var(--tt-metal-dark);
  }
  .shell {
    fill: var(--tt-metal-mid);
    stroke: var(--tt-metal-dark);
    stroke-width: 1;
  }
  .finger {
    stroke: var(--tt-metal);
    stroke-width: 3.2;
    stroke-linecap: round;
  }
  .cartridge {
    fill: #141414;
  }
  .stylus {
    fill: var(--led);
  }
</style>
