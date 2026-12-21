import { describe, expect, it } from 'vitest';
import {
  angleForProgress,
  angleForRadius,
  PLATTER_DEG_PER_SEC,
  PLATTER_RPM,
  PlatterMotor,
  RPM_33_DEG_PER_SEC,
  SPIN_DOWN_MS,
  SPIN_UP_MS,
  stepTonearm,
  stylusRadius,
  tonearmSettled,
  tonearmTarget,
  type TonearmGeometry,
  type TonearmState,
} from './turntable-math';
import { TONEARM_GEOMETRY } from './turntable-geometry';

describe('PlatterMotor', () => {
  it('exposes 33 1/3 rpm as a reference constant (200 deg/s)', () => {
    expect(RPM_33_DEG_PER_SEC).toBeCloseTo(200, 10);
  });

  it('runs the platter at 12 rpm = 72 deg/s (one turn every 5 s)', () => {
    expect(PLATTER_RPM).toBe(12);
    expect(PLATTER_DEG_PER_SEC).toBeCloseTo(72, 10);
    const m = new PlatterMotor(0);
    m.setSpeedImmediately(PLATTER_DEG_PER_SEC, 0);
    expect(m.angle(1000)).toBeCloseTo(72, 6);
    expect(m.angle(5000)).toBeCloseTo(360, 6); // one revolution every 5 s
  });

  it('spins up over 1.2 s with an eased start', () => {
    const m = new PlatterMotor(0);
    m.setRunning(true, 0);
    expect(m.speed(0)).toBe(0);
    expect(m.speed(SPIN_UP_MS / 4)).toBeLessThan(PLATTER_DEG_PER_SEC / 4); // slow start
    expect(m.speed(SPIN_UP_MS / 2)).toBeCloseTo(36, 6);
    expect(m.speed(SPIN_UP_MS)).toBeCloseTo(72, 6);
    // Integral of smoothstep over the ramp = half the distance at full speed.
    expect(m.angle(SPIN_UP_MS)).toBeCloseTo(72 * 1.2 * 0.5, 6);
    expect(m.angle(SPIN_UP_MS + 1000)).toBeCloseTo(43.2 + 72, 6);
  });

  it('coasts down over 2 s with an ease-out', () => {
    const m = new PlatterMotor(0);
    m.setSpeedImmediately(PLATTER_DEG_PER_SEC, 0);
    m.setRunning(false, 0);
    expect(m.speed(SPIN_DOWN_MS / 2)).toBeCloseTo(18, 6); // 1 - (1 - 0.5)^2 = 0.75 of speed lost
    expect(m.speed(SPIN_DOWN_MS)).toBe(0);
    expect(m.isMoving(SPIN_DOWN_MS)).toBe(false);
    // Coast distance = 2 s * 72 deg/s * (1 - 2/3).
    expect(m.angle(SPIN_DOWN_MS)).toBeCloseTo((2 * 72) / 3, 6);
    expect(m.angle(SPIN_DOWN_MS + 5000)).toBeCloseTo((2 * 72) / 3, 6);
  });

  it('keeps angle and speed continuous when toggled mid-ramp', () => {
    const m = new PlatterMotor(0);
    m.setRunning(true, 0);
    const t = 600;
    const angle = m.angle(t);
    const speed = m.speed(t);
    m.setRunning(false, t);
    expect(m.angle(t)).toBeCloseTo(angle, 9);
    expect(m.speed(t)).toBeCloseTo(speed, 9);
    // Speed is monotonically decreasing afterwards.
    let last = speed;
    for (let x = t; x <= t + SPIN_DOWN_MS; x += 50) {
      const s = m.speed(x);
      expect(s).toBeLessThanOrEqual(last + 1e-9);
      last = s;
    }
    expect(m.speed(t + SPIN_DOWN_MS)).toBe(0);
  });

  it('scales partial ramps by the speed still to change', () => {
    const m = new PlatterMotor(0);
    m.setSpeedImmediately(36, 0);
    m.setRunning(true, 0);
    expect(m.speed(SPIN_UP_MS / 2)).toBeCloseTo(72, 6);
  });

  it('wraps the display angle into [0, 360)', () => {
    const m = new PlatterMotor(0, -30);
    expect(m.displayAngle(0)).toBeCloseTo(330, 6);
    m.setSpeedImmediately(72, 0);
    expect(m.displayAngle(22500)).toBeCloseTo((72 * 22.5 - 30) % 360, 6);
  });

  it('ignores repeated setRunning calls', () => {
    const m = new PlatterMotor(0);
    m.setRunning(true, 0);
    m.setRunning(true, 600); // must not restart the ramp
    expect(m.speed(SPIN_UP_MS)).toBeCloseTo(72, 6);
  });
});

describe('tonearm geometry', () => {
  const geo: TonearmGeometry = TONEARM_GEOMETRY;

  it('puts the stylus on the requested groove radius', () => {
    for (const r of [geo.outerGrooveRadius, 150, geo.innerGrooveRadius]) {
      expect(stylusRadius(geo, angleForRadius(geo, r))).toBeCloseTo(r, 6);
    }
  });

  it('moves inwards as progress increases', () => {
    const a0 = angleForProgress(geo, 0);
    const a1 = angleForProgress(geo, 1);
    expect(a1).toBeGreaterThan(a0);
    expect(stylusRadius(geo, a0)).toBeCloseTo(geo.outerGrooveRadius, 6);
    expect(stylusRadius(geo, a1)).toBeCloseTo(geo.innerGrooveRadius, 6);
    let last = -Infinity;
    for (let p = 0; p <= 1; p += 0.05) {
      const a = angleForProgress(geo, p);
      expect(a).toBeGreaterThan(last);
      last = a;
    }
  });

  it('clamps progress', () => {
    expect(angleForProgress(geo, -1)).toBeCloseTo(angleForProgress(geo, 0), 9);
    expect(angleForProgress(geo, 2)).toBeCloseTo(angleForProgress(geo, 1), 9);
    expect(angleForProgress(geo, Number.NaN)).toBeCloseTo(angleForProgress(geo, 0), 9);
  });

  it('rests off the record', () => {
    expect(stylusRadius(geo, geo.restAngle)).toBeGreaterThan(geo.outerGrooveRadius + 30);
    expect(geo.restAngle).toBeLessThan(angleForProgress(geo, 0));
  });

  it('maps modes to targets', () => {
    expect(tonearmTarget(geo, 'rest', 0.5)).toEqual({ angle: geo.restAngle, lift: false });
    expect(tonearmTarget(geo, 'cue', 0.5)).toEqual({ angle: angleForProgress(geo, 0.5), lift: true });
    expect(tonearmTarget(geo, 'play', 0.5)).toEqual({ angle: angleForProgress(geo, 0.5), lift: false });
  });
});

describe('stepTonearm', () => {
  const geo = TONEARM_GEOMETRY;

  function simulate(state: TonearmState, target: ReturnType<typeof tonearmTarget>, ms: number) {
    const frames: TonearmState[] = [];
    let s = state;
    for (let t = 0; t < ms; t += 16) {
      s = stepTonearm(s, target, 16);
      frames.push(s);
    }
    return frames;
  }

  it('drops onto the record: lift, swing, then lower', () => {
    const start: TonearmState = { angle: geo.restAngle, lift: 0 };
    const target = tonearmTarget(geo, 'play', 0);
    const frames = simulate(start, target, 5000);
    // Never swings while the stylus is touching (lift < 1).
    let prev = start;
    let sawLifted = false;
    for (const f of frames) {
      const far = Math.abs(target.angle - prev.angle) > 0.35;
      if (f.angle !== prev.angle && far) expect(f.lift).toBeGreaterThanOrEqual(0.999);
      if (f.lift === 1) sawLifted = true;
      prev = f;
    }
    expect(sawLifted).toBe(true);
    const last = frames[frames.length - 1]!;
    expect(last.angle).toBeCloseTo(target.angle, 6);
    expect(last.lift).toBe(0);
    expect(tonearmSettled(last, target)).toBe(true);
  });

  it('follows small progress changes directly while lowered', () => {
    const a = angleForProgress(geo, 0.5);
    const s = stepTonearm({ angle: a, lift: 0 }, tonearmTarget(geo, 'play', 0.501), 16);
    expect(s.lift).toBe(0);
    expect(s.angle).toBeCloseTo(angleForProgress(geo, 0.501), 9);
  });

  it('lifts in place when paused', () => {
    const a = angleForProgress(geo, 0.3);
    const frames = simulate({ angle: a, lift: 0 }, tonearmTarget(geo, 'cue', 0.3), 1000);
    const last = frames[frames.length - 1]!;
    expect(last.lift).toBe(1);
    expect(last.angle).toBeCloseTo(a, 9);
  });

  it('caps the frame delta so a backgrounded tab does not teleport the arm', () => {
    const s = stepTonearm({ angle: geo.restAngle, lift: 1 }, tonearmTarget(geo, 'play', 1), 10_000);
    expect(Math.abs(s.angle - geo.restAngle)).toBeLessThanOrEqual(32 * 0.1 + 1e-9);
  });
});
