import { describe, expect, it } from 'vitest';
import { MARQUEE_HOLD, MARQUEE_MAX_SPEED, marqueeTiming, repeatInfo, sourceLabel, turntableVisual } from './player-ui';

describe('turntableVisual', () => {
  it('stays static with the arm at rest when nothing is loaded', () => {
    for (const s of ['idle', 'loading', 'playing', 'paused', 'error'] as const) {
      expect(turntableVisual(s, false)).toEqual({ spinning: false, armMode: 'rest', dimmed: false });
    }
  });
  it('spins with the arm on the groove while playing', () => {
    expect(turntableVisual('playing', true)).toEqual({ spinning: true, armMode: 'play', dimmed: false });
  });
  it('lifts the arm while scrubbing but keeps spinning', () => {
    expect(turntableVisual('playing', true, true)).toEqual({ spinning: true, armMode: 'cue', dimmed: false });
  });
  it('stops, keeps the arm over the record and dims when paused', () => {
    expect(turntableVisual('paused', true)).toEqual({ spinning: false, armMode: 'cue', dimmed: true });
  });
  it('cues the arm without spinning while loading', () => {
    expect(turntableVisual('loading', true)).toEqual({ spinning: false, armMode: 'cue', dimmed: false });
  });
  it('returns the arm to rest when the track ended (idle) or failed', () => {
    expect(turntableVisual('idle', true).armMode).toBe('rest');
    expect(turntableVisual('error', true).armMode).toBe('rest');
    expect(turntableVisual('idle', true).spinning).toBe(false);
  });
});

describe('repeatInfo', () => {
  it('distinguishes off, all and one', () => {
    expect(repeatInfo('off')).toMatchObject({ on: false, icon: 'repeat' });
    expect(repeatInfo('all')).toMatchObject({ on: true, icon: 'repeat' });
    expect(repeatInfo('one')).toMatchObject({ on: true, icon: 'repeatOne' });
    expect(new Set(['off', 'all', 'one'].map((m) => repeatInfo(m as 'off').label)).size).toBe(3);
  });
});

describe('sourceLabel', () => {
  it('names the source', () => {
    expect(sourceLabel(true)).toBe('YouTube');
    expect(sourceLabel(false)).toBe('YouTube Music');
  });
});

describe('marqueeTiming', () => {
  it('does not run when the text fits', () => {
    expect(marqueeTiming(100, 200, 20, 48).run).toBe(false);
    expect(marqueeTiming(200, 200, 20, 48).run).toBe(false);
  });
  it('runs when the text overflows, unless motion is reduced or unmeasured', () => {
    expect(marqueeTiming(300, 200, 20, 48).run).toBe(true);
    expect(marqueeTiming(300, 200, 20, 48, true).run).toBe(false);
    expect(marqueeTiming(300, 0, 20, 48).run).toBe(false);
  });
  it('caps the speed so fast callers still scroll slowly', () => {
    const t = marqueeTiming(352, 200, 80, 48);
    expect(t.distance).toBe(400);
    expect(t.duration).toBeCloseTo(400 / MARQUEE_MAX_SPEED / (1 - MARQUEE_HOLD), 6);
  });
  it('honours slower speeds', () => {
    const t = marqueeTiming(352, 200, 10, 48);
    expect(t.duration).toBeCloseTo(40 / (1 - MARQUEE_HOLD), 6);
  });
});
