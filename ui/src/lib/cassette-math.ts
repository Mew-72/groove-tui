/**
 * Cassette reel math. Tape runs past the head at constant speed, so the reel with less tape
 * spins faster (angular speed = tape speed / pack radius), and tape area moves from the supply
 * reel to the take-up reel as the track plays.
 *
 * Radii are relative to a full pack (1.0). Speeds are degrees per second.
 */

/** Hub radius relative to a full tape pack. */
export const HUB_RATIO = 0.36;
/** Angular speed of a reel whose pack is down to the bare hub (about 250 deg/s on a real deck). */
export const HUB_DEG_PER_SEC = 250;

export interface TapePacks {
  /** Left reel, full at the start of the track. */
  supply: number;
  /** Right reel, full at the end. */
  takeup: number;
}

function clamp01(p: number): number {
  return Number.isFinite(p) ? Math.min(1, Math.max(0, p)) : 0;
}

/** Pack radii for playback progress 0..1. Tape area (r^2 - hub^2) is conserved. */
export function tapePacks(progress: number): TapePacks {
  const p = clamp01(progress);
  const hub2 = HUB_RATIO * HUB_RATIO;
  const tape = 1 - hub2;
  return {
    supply: Math.sqrt(hub2 + tape * (1 - p)),
    takeup: Math.sqrt(hub2 + tape * p),
  };
}

/** Angular speed (deg/s) of each reel at full transport speed. */
export function reelSpeeds(progress: number): TapePacks {
  const packs = tapePacks(progress);
  return {
    supply: (HUB_DEG_PER_SEC * HUB_RATIO) / packs.supply,
    takeup: (HUB_DEG_PER_SEC * HUB_RATIO) / packs.takeup,
  };
}
