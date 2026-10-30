import type { TonearmGeometry } from './turntable-math';

/** Turntable artwork coordinates (SVG viewBox units). Shared by the SVG layers and the math. */
export const VIEW = { w: 640, h: 560 } as const;
export const SPINDLE = { x: 262, y: 282 } as const;
export const PLATTER_R = 236;
export const RECORD_R = 216;
export const LABEL_R = 72;
export const OUTER_GROOVE_R = 206;
export const INNER_GROOVE_R = 92;
export const PIVOT = { x: 552, y: 98 } as const;
export const ARM_LENGTH = 336;
export const REST_ANGLE = 3;

export const TONEARM_GEOMETRY: TonearmGeometry = {
  pivot: PIVOT,
  spindle: SPINDLE,
  armLength: ARM_LENGTH,
  outerGrooveRadius: OUTER_GROOVE_R,
  innerGrooveRadius: INNER_GROOVE_R,
  restAngle: REST_ANGLE,
};

/** CSS transform-origin (percent of the layer box) for a point in the viewBox. */
export function originOf(p: { x: number; y: number }): string {
  return `${((p.x / VIEW.w) * 100).toFixed(4)}% ${((p.y / VIEW.h) * 100).toFixed(4)}%`;
}
