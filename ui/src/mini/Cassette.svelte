<script lang="ts">
  import type { Track } from '../lib/ipc';
  import { cleanTitle } from '../lib/format';
  import { coverAt } from '../lib/cover';
  import { reelSpeeds, tapePacks } from '../lib/cassette-math';

  interface Props {
    track: Track | null;
    running: boolean;
    /** Progress 0..1, read every frame. */
    getProgress: () => number;
    /** Tape counter value (whole seconds). */
    counter: number;
    /** Window that owns the animation frames (the PiP window renders from the opener's JS). */
    win: Window;
    reducedMotion: boolean;
  }
  let { track, running, getProgress, counter, win, reducedMotion }: Props = $props();

  const uid = $props.id();

  // Artwork coordinates (viewBox 320 x 200).
  const VB = { w: 320, h: 200 };
  const WIN = { x: 92, y: 116, w: 146, h: 42 };
  const REEL_L = { x: 128, y: 137 };
  const REEL_R = { x: 202, y: 137 };
  const PACK_R = 31;
  const HUB_R = 11.5;

  const pct = (v: number, of: number) => `${((v / of) * 100).toFixed(3)}%`;
  const winStyle = `left:${pct(WIN.x, VB.w)};top:${pct(WIN.y, VB.h)};width:${pct(WIN.w, VB.w)};height:${pct(WIN.h, VB.h)}`;
  const at = (p: { x: number; y: number }, size: number) =>
    `left:${pct(p.x - WIN.x, WIN.w)};top:${pct(p.y - WIN.y, WIN.h)};width:${pct(size, WIN.w)}`;

  const title = $derived.by(() => {
    const t = track ? cleanTitle(track.title).toUpperCase() : 'BLANK TAPE';
    return t.length > 22 ? `${t.slice(0, 21)}…` : t;
  });
  const artists = $derived.by(() => {
    const a = track?.artists ?? 'Groove/33';
    return a.length > 34 ? `${a.slice(0, 33)}…` : a;
  });
  const counterText = $derived(String(Math.max(0, Math.floor(counter)) % 1000).padStart(3, '0'));
  let coverFailed = $state(false);
  $effect(() => {
    void track?.id;
    coverFailed = false;
  });
  const cover = $derived(track?.cover_url && !coverFailed ? coverAt(track.cover_url, 30) : null);

  // ---- motion: transport ramps quickly (a tape motor, not a heavy platter) ----------------
  let hubL: HTMLDivElement | undefined = $state();
  let hubR: HTMLDivElement | undefined = $state();
  let packL: HTMLDivElement | undefined = $state();
  let packR: HTMLDivElement | undefined = $state();
  let transport = 0; // 0..1
  let angleL = 0;
  let angleR = 0;
  let raf = 0;
  let last = 0;

  function write(progress: number) {
    const packs = tapePacks(progress);
    if (packL) packL.style.transform = `translate(-50%, -50%) scale(${packs.supply.toFixed(4)})`;
    if (packR) packR.style.transform = `translate(-50%, -50%) scale(${packs.takeup.toFixed(4)})`;
    if (hubL) hubL.style.transform = `translate(-50%, -50%) rotate(${angleL.toFixed(2)}deg)`;
    if (hubR) hubR.style.transform = `translate(-50%, -50%) rotate(${angleR.toFixed(2)}deg)`;
  }

  function frame(t: number) {
    raf = 0;
    const dt = Math.min(100, t - last) / 1000;
    last = t;
    const target = running && !reducedMotion ? 1 : 0;
    transport += (target - transport) * (1 - Math.exp(-dt / 0.18));
    if (Math.abs(target - transport) < 0.002) transport = target;
    const progress = getProgress();
    const speeds = reelSpeeds(progress);
    // Tape runs left to right: both reels turn clockwise.
    angleL = (angleL + speeds.supply * transport * dt) % 360;
    angleR = (angleR + speeds.takeup * transport * dt) % 360;
    write(progress);
    if (transport > 0 || target > 0) raf = win.requestAnimationFrame(frame);
  }

  $effect(() => {
    void running;
    void reducedMotion;
    if (!raf) {
      last = win.performance.now();
      raf = win.requestAnimationFrame(frame);
    }
  });

  // Keep packs right while paused (seeks) without running the loop.
  $effect(() => {
    void counter;
    if (!raf) write(getProgress());
  });

  $effect(() => () => {
    if (raf) win.cancelAnimationFrame(raf);
    raf = 0;
  });

  const teeth = [0, 60, 120, 180, 240, 300];
</script>

<div class="cassette" class:running aria-hidden="true">
  <svg class="layer" viewBox="0 0 {VB.w} {VB.h}" focusable="false">
    <defs>
      <clipPath id="{uid}-cover"><rect x="54" y="74" width="30" height="30" /></clipPath>
      <linearGradient id="{uid}-shell" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" class="c-shell-top" />
        <stop offset="1" class="c-shell-bottom" />
      </linearGradient>
    </defs>

    <!-- deck window -->
    <rect class="deck" x="0" y="0" width={VB.w} height={VB.h} rx="2" />
    <!-- accent stripes: three bands swooping in from the left edge -->
    <path class="stripe s1" d="M0 34 H118 L132 20 H320 V26 H135 L121 40 H0 Z" />
    <path class="stripe s2" d="M0 44 H124 L138 30 H320 V35 H141 L127 49 H0 Z" />
    <path class="stripe s3" d="M0 53 H130 L144 39 H320 V43 H147 L133 57 H0 Z" />

    <text x="14" y="16" class="brand">GROOVE/DECK</text>
    <text x="0" y="0" class="small" transform="translate(27 188) rotate(-90)">STEREO CASSETTE</text>

    <!-- tape counter -->
    <g transform="translate(254 46)">
      <rect width="52" height="15" rx="3" class="counter-bg" />
      <text x="26" y="11.5" class="counter" text-anchor="middle">{counterText}</text>
    </g>
    <!-- play direction -->
    <path class="dir" d="M246 53.5 l-8 -4.5 v9 z" />

    <!-- cassette shell -->
    <rect x="40" y="64" width="250" height="128" rx="9" fill="url(#{uid}-shell)" class="shell" />
    <circle cx="48" cy="72" r="2.4" class="screw" />
    <circle cx="282" cy="72" r="2.4" class="screw" />
    <circle cx="48" cy="184" r="2.4" class="screw" />
    <circle cx="282" cy="184" r="2.4" class="screw" />

    <!-- label -->
    <rect x="50" y="70" width="230" height="40" rx="4" class="label" />
    {#if cover}
      <image
        href={cover}
        x="54"
        y="74"
        width="30"
        height="30"
        preserveAspectRatio="xMidYMid slice"
        clip-path="url(#{uid}-cover)"
        onerror={() => (coverFailed = true)}
      />
    {:else}
      <rect x="54" y="74" width="30" height="30" class="cover-fallback" />
      <circle cx="69" cy="89" r="7" class="cover-fallback-ring" />
    {/if}
    <text x="92" y="86" class="label-title">{title}</text>
    <text x="92" y="99" class="label-sub">{artists}</text>
    <rect x="258" y="74" width="18" height="18" rx="2" class="side" />
    <text x="267" y="87.5" class="side-text" text-anchor="middle">A</text>
    <line x1="92" y1="104" x2="250" y2="104" class="label-rule" />

    <!-- window frame (contents are the HTML layers below) -->
    <rect x={WIN.x - 4} y={WIN.y - 4} width={WIN.w + 8} height={WIN.h + 8} rx="23" class="window-frame" />

    <!-- bottom: head opening -->
    <path d="M104 192 L114 172 H216 L226 192 Z" class="bridge" />
    <circle cx="134" cy="182" r="3.2" class="hole" />
    <circle cx="196" cy="182" r="3.2" class="hole" />
    <rect x="156" y="178" width="18" height="8" rx="1.5" class="hole" />
  </svg>

  <div class="window" style={winStyle}>
    <div class="pack" bind:this={packL} style="{at(REEL_L, PACK_R * 2)}"></div>
    <div class="pack" bind:this={packR} style="{at(REEL_R, PACK_R * 2)}"></div>
    <div class="hub" bind:this={hubL} style="{at(REEL_L, HUB_R * 2)}">
      <svg viewBox="-12 -12 24 24" focusable="false">
        <circle r="11.5" class="hub-ring" />
        <circle r="6.2" class="hub-core" />
        {#each teeth as a (a)}<rect x="-1.1" y="-6.4" width="2.2" height="3" class="tooth" transform="rotate({a})" />{/each}
      </svg>
    </div>
    <div class="hub" bind:this={hubR} style="{at(REEL_R, HUB_R * 2)}">
      <svg viewBox="-12 -12 24 24" focusable="false">
        <circle r="11.5" class="hub-ring" />
        <circle r="6.2" class="hub-core" />
        {#each teeth as a (a)}<rect x="-1.1" y="-6.4" width="2.2" height="3" class="tooth" transform="rotate({a})" />{/each}
      </svg>
    </div>
    <span class="glass"></span>
  </div>
</div>

<style>
  .cassette {
    position: relative;
    width: 100%;
    aspect-ratio: 320 / 200;
    --deck: #141416;
    --shell-top: #2b2b2e;
    --shell-bottom: #1d1d20;
    --label: #efece4;
    --label-fg: #151515;
    --tape: #4a2e22;
    --tape-edge: #6b4636;
    --hub: #e8e6e0;
    --stripe-1: var(--led);
    --stripe-2: #f2b44a;
    --stripe-3: #efece4;
  }
  :global([data-theme='light']) .cassette {
    --shell-top: #dcdad4;
    --shell-bottom: #c9c6bf;
    --hub: #fbfaf7;
  }
  .layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .c-shell-top {
    stop-color: var(--shell-top);
  }
  .c-shell-bottom {
    stop-color: var(--shell-bottom);
  }
  .deck {
    fill: var(--deck);
  }
  .stripe.s1 {
    fill: var(--stripe-1);
  }
  .stripe.s2 {
    fill: var(--stripe-2);
  }
  .stripe.s3 {
    fill: var(--stripe-3);
    opacity: 0.9;
  }
  .brand {
    fill: #efece4;
    font-family: var(--font-pixel);
    font-size: 11px;
  }
  .small {
    fill: rgba(239, 236, 228, 0.55);
    font-family: var(--font-sans);
    font-size: 6.5px;
    font-weight: 600;
    letter-spacing: 1.4px;
  }
  .counter-bg {
    fill: #050505;
    stroke: rgba(255, 255, 255, 0.15);
  }
  .counter {
    fill: var(--led);
    font-family: var(--font-pixel);
    font-size: 11px;
    letter-spacing: 2px;
  }
  .dir {
    fill: var(--stripe-2);
    opacity: 0.35;
    transition: opacity var(--dur-3);
  }
  .running .dir {
    opacity: 1;
    animation: blink 1.2s steps(2, jump-none) infinite;
  }
  .shell {
    stroke: rgba(0, 0, 0, 0.35);
    stroke-width: 1;
  }
  .screw {
    fill: rgba(0, 0, 0, 0.35);
    stroke: rgba(255, 255, 255, 0.18);
    stroke-width: 0.6;
  }
  .label {
    fill: var(--label);
  }
  .cover-fallback {
    fill: var(--label-fg);
  }
  .cover-fallback-ring {
    fill: none;
    stroke: var(--label);
    stroke-width: 1.2;
    opacity: 0.6;
  }
  .label-title {
    fill: var(--label-fg);
    font-family: var(--font-pixel);
    font-size: 10px;
  }
  .label-sub {
    fill: var(--label-fg);
    fill-opacity: 0.65;
    font-family: var(--font-sans);
    font-size: 8px;
    font-weight: 600;
  }
  .label-rule {
    stroke: var(--label-fg);
    stroke-opacity: 0.2;
    stroke-width: 0.6;
  }
  .side {
    fill: var(--label-fg);
  }
  .side-text {
    fill: var(--label);
    font-family: var(--font-pixel);
    font-size: 11px;
  }
  .window-frame {
    fill: rgba(0, 0, 0, 0.45);
    stroke: rgba(255, 255, 255, 0.12);
  }
  .bridge {
    fill: rgba(0, 0, 0, 0.3);
  }
  .hole {
    fill: #050505;
  }

  .window {
    position: absolute;
    overflow: hidden;
    border-radius: 999px;
    background: rgba(18, 14, 12, 0.85);
    contain: strict;
  }
  .pack,
  .hub {
    position: absolute;
    aspect-ratio: 1;
    border-radius: 50%;
    transform: translate(-50%, -50%);
    will-change: transform;
  }
  .pack {
    background: radial-gradient(circle, var(--tape) 0 60%, var(--tape-edge) 61% 63%, var(--tape) 64% 96%, var(--tape-edge) 97%);
  }
  .hub svg {
    display: block;
    width: 100%;
    height: 100%;
  }
  .hub-ring {
    fill: var(--hub);
  }
  .hub-core {
    fill: #1a1a1a;
  }
  .tooth {
    fill: var(--hub);
  }
  .glass {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: linear-gradient(180deg, rgba(255, 255, 255, 0.16), transparent 45%);
    pointer-events: none;
  }
  @keyframes blink {
    50% {
      opacity: 0.25;
    }
  }
</style>
