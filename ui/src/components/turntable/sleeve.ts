/**
 * Where the album sleeve stands beside the turntable, in the artwork's viewBox units
 * (640 x 560, the same box the turntable draws in), and how far the record slides to tuck
 * into it. The sleeve is drawn above the record and left of the plinth, so a record that
 * slides left disappears into the sleeve's open right edge.
 */
import { RECORD_R, SPINDLE, VIEW } from '../../lib/turntable-geometry';

/** Square sleeve, a little larger than the record so a tucked record never shows top or bottom. */
export const SLEEVE_SIZE = 452;
/** The open edge: just over the plinth's left margin, clear of the power knob and the strobe. */
export const SLEEVE_RIGHT = 30;
export const SLEEVE = {
  x: SLEEVE_RIGHT - SLEEVE_SIZE,
  y: SPINDLE.y - SLEEVE_SIZE / 2,
  w: SLEEVE_SIZE,
  h: SLEEVE_SIZE,
} as const;

/** Idle: the record's centre sits on the sleeve's open edge, half of it out. */
export const TUCK_DX = SLEEVE_RIGHT - SPINDLE.x;
/** Track change: the old record travels this much further in before it fades. */
export const SWAP_DX = -154;

/** viewBox units -> percent of the turntable box. */
export const pctX = (v: number): number => (v / VIEW.w) * 100;
export const pctY = (v: number): number => (v / VIEW.h) * 100;

/** CSS box (percent of the turntable box) for the sleeve. */
export function sleeveBox(): { left: string; top: string; width: string; height: string } {
  return {
    left: `${pctX(SLEEVE.x).toFixed(4)}%`,
    top: `${pctY(SLEEVE.y).toFixed(4)}%`,
    width: `${pctX(SLEEVE.w).toFixed(4)}%`,
    height: `${pctY(SLEEVE.h).toFixed(4)}%`,
  };
}

/** True when a record with its centre at `cx` lies wholly inside the sleeve (hidden). */
export function hiddenInSleeve(cx: number): boolean {
  return cx - RECORD_R >= SLEEVE.x && cx + RECORD_R <= SLEEVE.x + SLEEVE.w;
}
