/**
 * Pure maths for the menu's liquid reveal (wide layout). Everything is a function of one
 * progress value t in [0, 1]: t = 0 is a point at the menu button's centre, t = 1 is a shape
 * that covers the whole sheet (so the component can drop the clip-path with no visible change).
 *
 *  - Radius: an underdamped spring step response (slight overshoot) on warped time p^WARP, so
 *    it oozes out slowly, runs fast through the middle and glides in.
 *  - Drag: every control point runs on its own lagged clock. Directions with a longer way to
 *    the sheet's edge lag more, so the front trails towards the far corner like thick liquid.
 *  - Wobble: two phase-shifted sines per point, scaled by an envelope that is exactly 0 at t = 1.
 *  - Droplets: a few small bubbles that detach ahead of the front and merge back in.
 * Deterministic for a given seed. No DOM access.
 */

/** Spring constants in units of the warped clock s in [0, 1]. Overshoot is about 8%. */
export const SPRING = { zeta: 0.62, omega: 7, warp: 1.35 } as const;

export const LIQUID = {
  /** Full open, t 0 -> 1. */
  openMs: 900,
  /** Close speed, t 1 -> 0, after the ramp below; ~520ms in total with the ramp. */
  closeMs: 440,
  /** The close starts from rest and reaches full speed over this long (viscous inertia). */
  closeRampMs: 140,
  /** Sheet content starts once the front has covered this share of the target radius. */
  revealAt: 0.4,
  /** Largest per-point lag, as a share of the clock. */
  drag: 0.16,
  /** Wobble: largest offset in px and as a share of the point's radius. */
  ampPx: 46,
  ampRel: 0.11,
  /** Wobble frequencies in cycles per t. */
  freq: [2.1, 3.4] as const,
  /** Extra room to the right of the sheet so its drop shadow is covered at t = 1. */
  shadowPad: 100,
} as const;

/** Front control points span this arc (radians, y down): a bit past both walls of the corner. */
const FRONT_FROM = -0.15 * Math.PI;
const FRONT_TO = 0.65 * Math.PI;
const FRONT_POINTS = 8;
/** Two points behind the origin close the loop (they cover the strip above/left of the button). */
const BACK_ANGLES = [Math.PI, 1.5 * Math.PI] as const;

const DROPLETS = [
  { point: 2, size: 9, lead: 34, from: 0.06 },
  { point: 4, size: 12, lead: 46, from: 0.1 },
  { point: 5, size: 7, lead: 28, from: 0.16 },
] as const;
const DROPLET_SPAN = 0.58;

export interface BlobGeometry {
  /** Origin (button centre) in the sheet's own coordinates. */
  ox: number;
  oy: number;
  width: number;
  height: number;
  /** Final radius: covers every corner of the sheet (plus shadow pad) with a margin. */
  radius: number;
  angles: number[];
  /** Per point lag in [0, LIQUID.drag]. */
  lags: number[];
  /** Two phases per point. */
  phases: [number, number][];
  /** Wobble scale per point (back points wobble less). */
  wobble: number[];
  /** Clock value at which the most lagged point reaches the full radius. */
  pEnd: number;
}

export interface Droplet {
  x: number;
  y: number;
  r: number;
  /** A bump on the front under the droplet, for the goo neck. */
  sx: number;
  sy: number;
  sr: number;
}

const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);

/** Mulberry32: small seeded PRNG, returns [0, 1). */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let x = a;
    x = Math.imul(x ^ (x >>> 15), x | 1);
    x ^= x + Math.imul(x ^ (x >>> 7), x | 61);
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

/** Underdamped step response x(s): x(0) = 0, x'(0) = 0, peaks above 1, settles to 1. */
export function springStep(s: number, zeta = SPRING.zeta, omega = SPRING.omega): number {
  if (s <= 0) return 0;
  const k = zeta * omega;
  const wd = omega * Math.sqrt(1 - zeta * zeta);
  return 1 - Math.exp(-k * s) * (Math.cos(wd * s) + (k / wd) * Math.sin(wd * s));
}

/** The viscous ease on the raw clock p: spring on warped time. */
export function viscousEase(p: number): number {
  return springStep(Math.pow(clamp01(p), SPRING.warp));
}

/** First p where viscousEase(p) >= 1 (just before the overshoot peak). */
export function firstArrival(): number {
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 60; i++) {
    const mid = (lo + hi) / 2;
    if (viscousEase(mid) >= 1) hi = mid;
    else lo = mid;
  }
  return hi;
}
const P_ARRIVE = firstArrival();

/** Wobble envelope: 0 at t = 0 (nothing to wobble), peaks early, exactly 0 at t = 1. */
export function noiseEnvelope(t: number): number {
  const c = clamp01(t);
  return Math.min(1, c * 8) * Math.pow(1 - c, 1.6);
}

/** Distance from (ox, oy) along angle a to the edge of [0, w] x [0, h]. */
function exitDistance(ox: number, oy: number, w: number, h: number, a: number): number {
  const dx = Math.cos(a);
  const dy = Math.sin(a);
  let best = Infinity;
  if (dx > 1e-6) best = Math.min(best, (w - ox) / dx);
  if (dx < -1e-6) best = Math.min(best, -ox / dx);
  if (dy > 1e-6) best = Math.min(best, (h - oy) / dy);
  if (dy < -1e-6) best = Math.min(best, -oy / dy);
  return Number.isFinite(best) ? Math.max(0, best) : 0;
}

/** Origin for the blob: the button's centre in sheet coordinates, or a fallback near the corner. */
export function liquidOrigin(
  button: { left: number; top: number; width: number; height: number } | null | undefined,
  sheet: { left: number; top: number },
): { x: number; y: number } {
  if (!button || button.width <= 0 || button.height <= 0) return { x: 32, y: 32 };
  return { x: button.left + button.width / 2 - sheet.left, y: button.top + button.height / 2 - sheet.top };
}

export function makeGeometry(opts: {
  originX: number;
  originY: number;
  width: number;
  height: number;
  seed?: number;
  padRight?: number;
}): BlobGeometry {
  const { originX: ox, originY: oy } = opts;
  const width = Math.max(1, opts.width);
  const height = Math.max(1, opts.height);
  const coverW = width + (opts.padRight ?? LIQUID.shadowPad);
  const rand = rng(opts.seed ?? 33);

  const corners: [number, number][] = [
    [0, 0],
    [coverW, 0],
    [0, height],
    [coverW, height],
  ];
  const cover = Math.max(...corners.map(([x, y]) => Math.hypot(x - ox, y - oy)));
  // The spline between points sits slightly inside the circle through them: keep a margin.
  const radius = cover * 1.015 + 4;

  const angles: number[] = [];
  for (let i = 0; i < FRONT_POINTS; i++) angles.push(FRONT_FROM + ((FRONT_TO - FRONT_FROM) * i) / (FRONT_POINTS - 1));
  angles.push(...BACK_ANGLES);

  const exits = angles.map((a, i) => (i < FRONT_POINTS ? exitDistance(ox, oy, coverW, height, a) : 0));
  const maxExit = Math.max(1, ...exits);
  const lags = exits.map((e, i) =>
    i < FRONT_POINTS ? LIQUID.drag * (0.25 + 0.75 * (e / maxExit)) * (0.85 + 0.15 * rand()) : 0,
  );
  const phases = angles.map((): [number, number] => [rand() * Math.PI * 2, rand() * Math.PI * 2]);
  const wobble = angles.map((_, i) => (i < FRONT_POINTS ? 0.75 + 0.5 * rand() : 0.5));

  const maxLag = Math.max(...lags);
  const pEnd = maxLag + P_ARRIVE * (1 - maxLag);
  return { ox, oy, width, height, radius, angles, lags, phases, wobble, pEnd };
}

/** Lagged clock of point i at progress t. */
function pointClock(g: BlobGeometry, i: number, t: number): number {
  const d = g.lags[i]!;
  return clamp01((clamp01(t) * g.pEnd - d) / (1 - d));
}

/** Noise-free radius of each point. At t = 1 every point is >= g.radius. */
export function smoothRadii(g: BlobGeometry, t: number): number[] {
  return g.angles.map((_, i) => g.radius * viscousEase(pointClock(g, i, t)));
}

/** Radius of the un-lagged front, as a share of the target (for content timing). */
export function frontShare(t: number, g: BlobGeometry): number {
  return viscousEase(clamp01(t) * g.pEnd);
}

/** Smallest t where the un-lagged front has covered `share` of the target radius. */
export function timeToShare(share: number, g: BlobGeometry): number {
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 40; i++) {
    const mid = (lo + hi) / 2;
    if (frontShare(mid, g) >= share) hi = mid;
    else lo = mid;
  }
  return hi;
}

/** Radii with the wobble applied. */
export function blobRadii(g: BlobGeometry, t: number): number[] {
  const env = noiseEnvelope(t);
  const base = smoothRadii(g, t);
  if (env === 0) return base;
  const [f1, f2] = LIQUID.freq;
  const tau = Math.PI * 2 * clamp01(t);
  return base.map((r, i) => {
    const [a, b] = g.phases[i]!;
    const amp = Math.min(LIQUID.ampPx, r * LIQUID.ampRel) * env * g.wobble[i]!;
    const n = 0.65 * Math.sin(a + f1 * tau) + 0.35 * Math.sin(b + f2 * tau);
    return Math.max(0, r + amp * n);
  });
}

function points(g: BlobGeometry, t: number): [number, number][] {
  const radii = blobRadii(g, t);
  return g.angles.map((a, i) => [g.ox + Math.cos(a) * radii[i]!, g.oy + Math.sin(a) * radii[i]!]);
}

const f1 = (v: number) => (Math.round(v * 10) / 10).toString();

/** Closed Catmull-Rom spline through the points, as an SVG / CSS path() string. */
export function blobPath(g: BlobGeometry, t: number): string {
  const pts = points(g, t);
  const n = pts.length;
  const at = (i: number) => pts[(i + n) % n]!;
  const [x0, y0] = at(0);
  let d = `M${f1(x0)} ${f1(y0)}`;
  for (let i = 0; i < n; i++) {
    const p0 = at(i - 1);
    const p1 = at(i);
    const p2 = at(i + 1);
    const p3 = at(i + 2);
    const c1x = p1[0] + (p2[0] - p0[0]) / 6;
    const c1y = p1[1] + (p2[1] - p0[1]) / 6;
    const c2x = p2[0] - (p3[0] - p1[0]) / 6;
    const c2y = p2[1] - (p3[1] - p1[1]) / 6;
    d += `C${f1(c1x)} ${f1(c1y)} ${f1(c2x)} ${f1(c2y)} ${f1(p2[0])} ${f1(p2[1])}`;
  }
  return d + 'Z';
}

/** Droplets that lead the front and merge back; r = 0 when a droplet is inside the sheet. */
export function droplets(g: BlobGeometry, t: number): Droplet[] {
  const radii = blobRadii(g, t);
  return DROPLETS.map((d) => {
    const u = clamp01((clamp01(t) - d.from) / DROPLET_SPAN);
    const wave = Math.sin(Math.PI * u);
    if (u <= 0 || u >= 1 || wave <= 0) return { x: g.ox, y: g.oy, r: 0, sx: g.ox, sy: g.oy, sr: 0 };
    const a = g.angles[d.point]!;
    const front = radii[d.point]!;
    const lead = d.lead * Math.pow(wave, 1.3);
    const r = d.size * Math.min(1, wave * 3);
    const cos = Math.cos(a);
    const sin = Math.sin(a);
    const stub = front - r * 0.4;
    return {
      x: g.ox + cos * (front + lead),
      y: g.oy + sin * (front + lead),
      r,
      sx: g.ox + cos * stub,
      sy: g.oy + sin * stub,
      sr: r * 1.3,
    };
  });
}
