import { describe, expect, it } from 'vitest';
import { PositionInterpolator } from './interpolate';

function playingAt(pos: number, now = 0, duration = 200) {
  const ip = new PositionInterpolator();
  ip.reset(now, duration);
  ip.ingest(pos, duration, now);
  ip.setPlaying(true, now);
  return ip;
}

describe('PositionInterpolator', () => {
  it('extrapolates at 1x between samples while playing', () => {
    const ip = playingAt(10, 1000);
    expect(ip.position(1000)).toBeCloseTo(10, 6);
    expect(ip.position(1250)).toBeCloseTo(10.25, 6);
    expect(ip.position(1500)).toBeCloseTo(10.5, 6);
  });

  it('freezes while paused', () => {
    const ip = playingAt(10, 0);
    ip.setPlaying(false, 500);
    expect(ip.position(500)).toBeCloseTo(10.5, 6);
    expect(ip.position(5000)).toBeCloseTo(10.5, 6);
  });

  it('resumes from the frozen position', () => {
    const ip = playingAt(10, 0);
    ip.setPlaying(false, 500);
    ip.setPlaying(true, 2000);
    expect(ip.position(2100)).toBeCloseTo(10.6, 6);
  });

  it('clamps to [0, duration]', () => {
    const ip = playingAt(199.9, 0, 200);
    expect(ip.position(1000)).toBe(200);
    ip.seek(-5, 1000);
    expect(ip.position(1000)).toBe(0);
  });

  it('stops extrapolating after a long gap without samples', () => {
    const ip = playingAt(10, 0);
    expect(ip.position(10_000)).toBeCloseTo(11.5, 6);
  });

  it('never runs backwards when a sample is slightly behind', () => {
    const ip = playingAt(10, 0);
    let last = ip.position(0);
    // Samples every 50 ms that lag the clock by 40 ms (jittery backend).
    for (let t = 50; t <= 2000; t += 10) {
      if (t % 50 === 0) ip.ingest(10 + (t - 40) / 1000, 200, t);
      const p = ip.position(t);
      expect(p).toBeGreaterThanOrEqual(last - 1e-9);
      last = p;
    }
    // Converges onto the backend's reported clock.
    expect(ip.position(2000)).toBeCloseTo(10 + 1.96, 1);
  });

  it('is continuous when a sample is slightly ahead', () => {
    const ip = playingAt(10, 0);
    const before = ip.position(100);
    ip.ingest(10.2, 200, 100); // 100 ms ahead of the estimate
    const after = ip.position(100);
    expect(after).toBeCloseTo(before, 6);
    // ...and catches up within a few smoothing time constants.
    expect(ip.position(1100)).toBeCloseTo(11.2, 2);
  });

  it('snaps on large jumps (backend seek, previous restart)', () => {
    const ip = playingAt(50, 0);
    ip.ingest(0.05, 200, 100);
    expect(ip.position(100)).toBeCloseTo(0.05, 6);
  });

  it('ignores stale samples right after a local seek', () => {
    const ip = playingAt(30, 0);
    ip.seek(120, 100);
    expect(ip.position(100)).toBe(120);
    // A sample emitted before the backend processed the seek.
    expect(ip.ingest(30.1, 200, 120)).toBe(false);
    expect(ip.position(120)).toBeCloseTo(120.02, 6);
    // The first matching sample ends the guard.
    expect(ip.ingest(120.05, 200, 160)).toBe(true);
    expect(ip.ingest(121, 200, 1200)).toBe(true);
  });

  it('gives up the seek guard after the timeout', () => {
    const ip = playingAt(30, 0);
    ip.seek(120, 0);
    expect(ip.ingest(30, 200, 2000)).toBe(true);
    expect(ip.position(2000)).toBeCloseTo(30, 6);
  });

  it('resets for a new track', () => {
    const ip = playingAt(80, 0);
    ip.reset(500, 150);
    expect(ip.durationSecs).toBe(150);
    expect(ip.position(500)).toBe(0);
  });

  it('takes duration from samples when the track had none', () => {
    const ip = new PositionInterpolator();
    ip.reset(0, 0);
    ip.ingest(5, 0, 0);
    expect(ip.durationSecs).toBe(0);
    ip.ingest(5, 240, 10);
    expect(ip.durationSecs).toBe(240);
  });

  it('treats non-finite input as 0', () => {
    const ip = new PositionInterpolator();
    ip.reset(0, 100);
    ip.ingest(Number.NaN, 100, 0);
    expect(ip.position(0)).toBe(0);
  });
});
