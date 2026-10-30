import { describe, expect, it } from 'vitest';
import { HUB_DEG_PER_SEC, HUB_RATIO, reelSpeeds, tapePacks } from './cassette-math';

describe('tapePacks', () => {
  it('starts with all tape on the supply reel and ends on the take-up reel', () => {
    expect(tapePacks(0)).toEqual({ supply: 1, takeup: HUB_RATIO });
    const end = tapePacks(1);
    expect(end.supply).toBeCloseTo(HUB_RATIO, 9);
    expect(end.takeup).toBeCloseTo(1, 9);
  });

  it('conserves tape area', () => {
    const hub2 = HUB_RATIO * HUB_RATIO;
    for (let p = 0; p <= 1; p += 0.1) {
      const { supply, takeup } = tapePacks(p);
      expect(supply * supply - hub2 + (takeup * takeup - hub2)).toBeCloseTo(1 - hub2, 9);
    }
  });

  it('is symmetric at the halfway point', () => {
    const { supply, takeup } = tapePacks(0.5);
    expect(supply).toBeCloseTo(takeup, 9);
  });

  it('clamps bad input', () => {
    expect(tapePacks(-1)).toEqual(tapePacks(0));
    expect(tapePacks(5)).toEqual(tapePacks(1));
    expect(tapePacks(Number.NaN)).toEqual(tapePacks(0));
  });
});

describe('reelSpeeds', () => {
  it('spins the emptier reel faster', () => {
    const start = reelSpeeds(0);
    expect(start.takeup).toBeCloseTo(HUB_DEG_PER_SEC, 9);
    expect(start.supply).toBeCloseTo(HUB_DEG_PER_SEC * HUB_RATIO, 9);
    const end = reelSpeeds(1);
    expect(end.supply).toBeCloseTo(HUB_DEG_PER_SEC, 9);
  });

  it('keeps tape speed (radius x angular speed) constant', () => {
    for (let p = 0; p <= 1; p += 0.25) {
      const packs = tapePacks(p);
      const speeds = reelSpeeds(p);
      expect(packs.supply * speeds.supply).toBeCloseTo(packs.takeup * speeds.takeup, 9);
    }
  });
});
