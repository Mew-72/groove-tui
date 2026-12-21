/**
 * Turntable motion math: platter speed ramps and tonearm geometry. Pure functions so they can
 * be unit-tested; the Svelte component only samples them once per animation frame.
 *
 * Angles are degrees, times are milliseconds, speeds are degrees per second.
 */

/** 33 1/3 rpm = 200 degrees per second (reference constant for real turntable speed). */
export const RPM_33_DEG_PER_SEC = (100 / 3) * 6;

/**
 * Platter display speed. Spun deliberately slower than a real deck (12 rpm = 72 deg/s,
 * one turn every 5 s) so the artwork and strobe read calmly on screen.
 */
export const PLATTER_RPM = 12;
export const PLATTER_DEG_PER_SEC = PLATTER_RPM * 6;

export const SPIN_UP_MS = 1200;
export const SPIN_DOWN_MS = 2000;

/** A velocity easing curve `f` (0..1 over u = 0..1) and its integral `F` (F(0) = 0). */
interface Curve {
  f(u: number): number;
  F(u: number): number;
}

/** Spin-up: smoothstep. Gentle start, settles onto speed without overshoot. */
const SPIN_UP_CURVE: Curve = {
  f: (u) => u * u * (3 - 2 * u),
  F: (u) => u * u * u - (u * u * u * u) / 2,
};

/** Spin-down: ease-out quad. Loses speed quickly at first, then coasts to a soft stop. */
const SPIN_DOWN_CURVE: Curve = {
  f: (u) => 1 - (1 - u) * (1 - u),
  F: (u) => u * u - (u * u * u) / 3,
};

interface Ramp {
  startAt: number;
  startAngle: number;
  fromSpeed: number;
  toSpeed: number;
  durationMs: number;
  curve: Curve;
}

/**
 * Platter motor. Speed ramps between 0 and 33 1/3 rpm; the angle is the exact integral of the
 * speed curve, so retargeting mid-ramp keeps both angle and speed continuous.
 */
export class PlatterMotor {
  private ramp: Ramp;

  constructor(now = 0, angle = 0) {
    this.ramp = {
      startAt: now,
      startAngle: angle,
      fromSpeed: 0,
      toSpeed: 0,
      durationMs: 0,
      curve: SPIN_UP_CURVE,
    };
  }

  /** Spin up (true) or coast down (false) starting at `now`. */
  setRunning(running: boolean, now: number): void {
    const target = running ? PLATTER_DEG_PER_SEC : 0;
    if (this.ramp.toSpeed === target) return;
    const speed = this.speed(now);
    const angle = this.angle(now);
    const full = running ? SPIN_UP_MS : SPIN_DOWN_MS;
    // A partial ramp (toggled mid-way) takes proportionally less time.
    const fraction = Math.abs(target - speed) / PLATTER_DEG_PER_SEC;
    this.ramp = {
      startAt: now,
      startAngle: angle,
      fromSpeed: speed,
      toSpeed: target,
      durationMs: full * fraction,
      curve: running ? SPIN_UP_CURVE : SPIN_DOWN_CURVE,
    };
  }

  /** Jump to a speed with no ramp (reduced motion, tests). */
  setSpeedImmediately(degPerSec: number, now: number): void {
    const angle = this.angle(now);
    this.ramp = { startAt: now, startAngle: angle, fromSpeed: degPerSec, toSpeed: degPerSec, durationMs: 0, curve: SPIN_UP_CURVE };
  }

  get running(): boolean {
    return this.ramp.toSpeed > 0;
  }

  speed(now: number): number {
    const { startAt, fromSpeed, toSpeed, durationMs, curve } = this.ramp;
    if (durationMs <= 0 || now >= startAt + durationMs) return toSpeed;
    const u = Math.max(0, (now - startAt) / durationMs);
    return fromSpeed + (toSpeed - fromSpeed) * curve.f(u);
  }

  /** Unwrapped angle in degrees. */
  angle(now: number): number {
    const { startAt, startAngle, fromSpeed, toSpeed, durationMs, curve } = this.ramp;
    const t = Math.max(0, now - startAt);
    if (durationMs <= 0) return startAngle + (toSpeed * t) / 1000;
    const rampSecs = durationMs / 1000;
    const u = Math.min(1, t / durationMs);
    let angle = startAngle + rampSecs * (fromSpeed * u + (toSpeed - fromSpeed) * curve.F(u));
    if (t > durationMs) angle += (toSpeed * (t - durationMs)) / 1000;
    return angle;
  }

  /** Angle in [0, 360) for rendering. */
  displayAngle(now: number): number {
    return ((this.angle(now) % 360) + 360) % 360;
  }

  /** True while the platter still moves (spinning or coasting). */
  isMoving(now: number): boolean {
    return this.speed(now) > 0.01;
  }
}

// ---------------------------------------------------------------------------
// Tonearm geometry. Coordinates are in the turntable SVG viewBox.
// The arm hangs straight down (+y) from the pivot at angle 0; positive angles swing it
// clockwise on screen, which moves the stylus left, towards the spindle.
// ---------------------------------------------------------------------------

export interface TonearmGeometry {
  pivot: { x: number; y: number };
  spindle: { x: number; y: number };
  /** Pivot to stylus distance. */
  armLength: number;
  /** Groove radii where the music starts and ends. */
  outerGrooveRadius: number;
  innerGrooveRadius: number;
  /** Angle when the arm sits on its rest. */
  restAngle: number;
}

/** Stylus position for an arm angle. */
export function stylusPoint(geo: TonearmGeometry, angleDeg: number): { x: number; y: number } {
  const a = (angleDeg * Math.PI) / 180;
  return { x: geo.pivot.x - geo.armLength * Math.sin(a), y: geo.pivot.y + geo.armLength * Math.cos(a) };
}

/** Distance from the spindle to the stylus at an arm angle. */
export function stylusRadius(geo: TonearmGeometry, angleDeg: number): number {
  const p = stylusPoint(geo, angleDeg);
  return Math.hypot(p.x - geo.spindle.x, p.y - geo.spindle.y);
}

/**
 * Arm angle that puts the stylus on a groove of radius `r` (law of cosines), choosing the
 * solution on the near side of the spindle.
 */
export function angleForRadius(geo: TonearmGeometry, r: number): number {
  const dx = geo.spindle.x - geo.pivot.x;
  const dy = geo.spindle.y - geo.pivot.y;
  const d = Math.hypot(dx, dy);
  // Angle of the pivot->spindle line in the same convention as the arm.
  const towardsSpindle = (Math.atan2(-dx, dy) * 180) / Math.PI;
  const L = geo.armLength;
  const cos = (d * d + L * L - r * r) / (2 * d * L);
  const phi = (Math.acos(Math.max(-1, Math.min(1, cos))) * 180) / Math.PI;
  return towardsSpindle - phi;
}

/** Arm angle for playback progress 0..1 (outer groove to inner groove). */
export function angleForProgress(geo: TonearmGeometry, progress: number): number {
  const p = Number.isFinite(progress) ? Math.max(0, Math.min(1, progress)) : 0;
  // Grooves are evenly spaced, so radius (not angle) is linear in time.
  const r = geo.outerGrooveRadius + (geo.innerGrooveRadius - geo.outerGrooveRadius) * p;
  return angleForRadius(geo, r);
}

export type TonearmMode = 'rest' | 'cue' | 'play';

export interface TonearmTarget {
  angle: number;
  /** Arm wants to be lifted regardless of position (pause, scrubbing, loading). */
  lift: boolean;
}

/**
 * Where the arm should go:
 *  - rest: on the arm rest, lowered (idle, no track)
 *  - cue:  hovering over the groove for `progress`, lifted (loading, paused, error, seeking)
 *  - play: on the groove for `progress`, lowered
 */
export function tonearmTarget(geo: TonearmGeometry, mode: TonearmMode, progress: number): TonearmTarget {
  if (mode === 'rest') return { angle: geo.restAngle, lift: false };
  return { angle: angleForProgress(geo, progress), lift: mode === 'cue' };
}

export interface TonearmState {
  angle: number;
  /** 0 = lowered, 1 = fully lifted */
  lift: number;
}

export const ARM_SWING_DEG_PER_SEC = 32;
export const ARM_LIFT_PER_SEC = 3.2;
/** Closer than this the arm counts as "arrived" and may be lowered. */
export const ARM_ARRIVE_DEG = 0.35;

/**
 * One animation step. The arm only swings while lifted, and only lowers once it has arrived,
 * so a seek reads as lift -> move -> drop. Small moves (normal playback) track directly.
 */
export function stepTonearm(state: TonearmState, target: TonearmTarget, dtMs: number): TonearmState {
  const dt = Math.max(0, Math.min(dtMs, 100)) / 1000;
  const diff = target.angle - state.angle;
  const far = Math.abs(diff) > ARM_ARRIVE_DEG;
  const wantLift = target.lift || far;

  let lift = state.lift;
  const liftStep = ARM_LIFT_PER_SEC * dt;
  lift = wantLift ? Math.min(1, lift + liftStep) : Math.max(0, lift - liftStep);

  let angle = state.angle;
  if (!far) {
    // Following the groove: track exactly.
    angle = target.angle;
  } else if (lift >= 0.999) {
    // Swing with an ease-out as it approaches.
    const maxStep = ARM_SWING_DEG_PER_SEC * dt;
    const eased = diff * Math.min(1, dt * 6);
    const step = Math.sign(diff) * Math.min(Math.abs(eased) + 0.02, maxStep);
    angle = Math.abs(step) >= Math.abs(diff) ? target.angle : angle + step;
  }
  return { angle, lift };
}

export function tonearmSettled(state: TonearmState, target: TonearmTarget): boolean {
  return Math.abs(state.angle - target.angle) <= ARM_ARRIVE_DEG && state.lift === (target.lift ? 1 : 0);
}
