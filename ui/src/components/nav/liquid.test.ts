import { describe, expect, it } from 'vitest';
import {
  LIQUID,
  blobPath,
  blobRadii,
  droplets,
  liquidOrigin,
  makeGeometry,
  noiseEnvelope,
  smoothRadii,
  springStep,
  timeToShare,
  viscousEase,
} from './liquid';

const geo = (seed = 33, width = 1344, height = 1080) => makeGeometry({ originX: 32, originY: 32, width, height, seed });

/** Parse "M x y C ... Z" into sampled outline points. */
function outline(d: string): [number, number][] {
  const nums = d.match(/-?\d+(\.\d+)?/g)!.map(Number);
  const pts: [number, number][] = [];
  let cx = nums[0]!;
  let cy = nums[1]!;
  for (let i = 2; i + 5 < nums.length; i += 6) {
    const [x1, y1, x2, y2, x3, y3] = nums.slice(i, i + 6) as [number, number, number, number, number, number];
    for (let k = 0; k <= 24; k++) {
      const u = k / 24;
      const v = 1 - u;
      pts.push([
        v * v * v * cx + 3 * v * v * u * x1 + 3 * v * u * u * x2 + u * u * u * x3,
        v * v * v * cy + 3 * v * v * u * y1 + 3 * v * u * u * y2 + u * u * u * y3,
      ]);
    }
    cx = x3;
    cy = y3;
  }
  return pts;
}

function inside(poly: [number, number][], x: number, y: number): boolean {
  let hit = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i]!;
    const [xj, yj] = poly[j]!;
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) hit = !hit;
  }
  return hit;
}

describe('liquid easing', () => {
  it('spring starts at rest, overshoots slightly and settles to 1', () => {
    expect(springStep(0)).toBe(0);
    expect(springStep(0.001)).toBeLessThan(0.001);
    let peak = 0;
    for (let s = 0; s <= 1; s += 0.001) peak = Math.max(peak, springStep(s));
    expect(peak).toBeGreaterThan(1.03);
    expect(peak).toBeLessThan(1.15);
    expect(Math.abs(springStep(1) - 1)).toBeLessThan(0.01);
  });

  it('viscous ease: slow start, fast middle', () => {
    const slope = (a: number, b: number) => (viscousEase(b) - viscousEase(a)) / (b - a);
    expect(slope(0, 0.05)).toBeLessThan(slope(0.25, 0.3) / 4);
  });
});

describe('liquid blob', () => {
  it('builds a valid closed cubic path', () => {
    const g = geo();
    for (const t of [0, 0.01, 0.3, 0.7, 1]) {
      const d = blobPath(g, t);
      expect(d).toMatch(/^M-?\d+(\.\d+)? -?\d+(\.\d+)?(C(-?\d+(\.\d+)? ){5}-?\d+(\.\d+)?)+Z$/);
      expect(d).not.toMatch(/NaN|Infinity/);
      expect(d.match(/C/g)!.length).toBe(g.angles.length);
    }
    expect(g.angles.length).toBeGreaterThanOrEqual(6);
    expect(g.angles.length).toBeLessThanOrEqual(10);
  });

  it('noise-free radius is monotonic up to the target, which it reaches at t = 1', () => {
    const g = geo();
    let prevMin = -1;
    for (let k = 0; k <= 400; k++) {
      const radii = smoothRadii(g, k / 400);
      const min = Math.min(...radii);
      expect(min).toBeGreaterThanOrEqual(prevMin - 1e-9);
      prevMin = min;
    }
    expect(Math.min(...smoothRadii(g, 1))).toBeGreaterThanOrEqual(g.radius - 1e-6);
    expect(Math.max(...smoothRadii(g, 0))).toBe(0);
  });

  it('far directions lag behind (drag)', () => {
    const g = geo();
    const r = smoothRadii(g, 0.5);
    // Point 0 points up-right into the near top wall; point 3 is near the far diagonal.
    expect(g.lags[3]!).toBeGreaterThan(g.lags[0]!);
    expect(r[3]!).toBeLessThan(r[0]!);
    expect(Math.max(...g.lags)).toBeLessThanOrEqual(LIQUID.drag);
  });

  it('wobble amplitude decays to exactly 0 at t = 1', () => {
    expect(noiseEnvelope(0)).toBe(0);
    expect(noiseEnvelope(1)).toBe(0);
    let prev = Infinity;
    for (let t = 0.2; t <= 1; t += 0.05) {
      const e = noiseEnvelope(t);
      expect(e).toBeLessThanOrEqual(prev);
      prev = e;
    }
    const g = geo();
    expect(blobRadii(g, 1)).toEqual(smoothRadii(g, 1));
    const mid = blobRadii(g, 0.4).map((r, i) => Math.abs(r - smoothRadii(g, 0.4)[i]!));
    expect(Math.max(...mid)).toBeGreaterThan(1);
  });

  it('covers the whole sheet and its shadow at t = 1', () => {
    for (const [w, h] of [
      [760, 900],
      [1344, 1080],
      [1240, 1400],
    ] as const) {
      const g = geo(7, w, h);
      const poly = outline(blobPath(g, 1));
      for (const [x, y] of [
        [0, 0],
        [w + LIQUID.shadowPad, 0],
        [0, h],
        [w + LIQUID.shadowPad, h],
        [w / 2, h / 2],
      ] as const)
        expect(inside(poly, x, y)).toBe(true);
    }
  });

  it('is deterministic for a seed', () => {
    expect(blobPath(geo(5), 0.37)).toBe(blobPath(geo(5), 0.37));
    expect(blobPath(geo(5), 0.37)).not.toBe(blobPath(geo(6), 0.37));
  });

  it('starts as a dot at the origin', () => {
    const g = geo();
    for (const r of blobRadii(g, 0)) expect(r).toBe(0);
    expect(blobPath(g, 0).startsWith('M32 32')).toBe(true);
  });

  it('droplets appear mid-way and are gone at both ends', () => {
    const g = geo();
    expect(droplets(g, 0).every((d) => d.r === 0)).toBe(true);
    expect(droplets(g, 1).every((d) => d.r === 0)).toBe(true);
    expect(droplets(g, 0.35).some((d) => d.r > 0)).toBe(true);
  });

  it('content reveal time sits in the middle of the open', () => {
    const t = timeToShare(LIQUID.revealAt, geo());
    expect(t).toBeGreaterThan(0.25);
    expect(t).toBeLessThan(0.6);
  });

  it('origin is the button centre in sheet coordinates', () => {
    expect(liquidOrigin({ left: 12, top: 12, width: 40, height: 40 }, { left: 0, top: 0 })).toEqual({ x: 32, y: 32 });
    expect(liquidOrigin(null, { left: 0, top: 0 })).toEqual({ x: 32, y: 32 });
  });
});
