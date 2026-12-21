import { describe, expect, it } from 'vitest';
import {
  clampOffset,
  encodeOffsets,
  formatOffset,
  lyricTime,
  MAX_SAVED_TRACKS,
  OFFSET_MAX_MS,
  parseOffsets,
} from './lyric-offset';

describe('clampOffset', () => {
  it('rounds to 10 ms and clamps', () => {
    expect(clampOffset(123)).toBe(120);
    expect(clampOffset(99999)).toBe(OFFSET_MAX_MS);
    expect(clampOffset(-99999)).toBe(-OFFSET_MAX_MS);
  });
  it('treats junk as zero', () => {
    expect(clampOffset(Number.NaN)).toBe(0);
    expect(clampOffset(Number.POSITIVE_INFINITY)).toBe(0);
    expect(Object.is(clampOffset(-0.2), 0)).toBe(true);
  });
});

describe('formatOffset', () => {
  it('shows a sign and one decimal for tenths', () => {
    expect(formatOffset(300)).toBe('+0.3s');
    expect(formatOffset(-1200)).toBe('\u22121.2s');
    expect(formatOffset(0)).toBe('0.0s');
  });
  it('shows two decimals for odd values', () => {
    expect(formatOffset(250)).toBe('+0.25s');
  });
});

describe('lyricTime', () => {
  it('a later offset reads an earlier part of the song', () => {
    expect(lyricTime(10, 0.12, 0)).toBeCloseTo(10.12);
    expect(lyricTime(10, 0.12, 500)).toBeCloseTo(9.62);
    expect(lyricTime(10, 0.12, -500)).toBeCloseTo(10.62);
  });
});

describe('stored offsets', () => {
  it('round-trips and drops zeros', () => {
    const raw = encodeOffsets({ a: 300, b: 0, c: -100 });
    expect(parseOffsets(raw)).toEqual({ a: 300, c: -100 });
  });
  it('ignores bad data', () => {
    expect(parseOffsets(null)).toEqual({});
    expect(parseOffsets('nope')).toEqual({});
    expect(parseOffsets('[1,2]')).toEqual({});
    expect(parseOffsets('{"a":"x","b":200}')).toEqual({ b: 200 });
  });
  it('keeps only the newest entries', () => {
    const map: Record<string, number> = {};
    for (let i = 0; i < MAX_SAVED_TRACKS + 20; i++) map[`t${i}`] = 100;
    const back = parseOffsets(encodeOffsets(map));
    expect(Object.keys(back)).toHaveLength(MAX_SAVED_TRACKS);
    expect(back['t0']).toBeUndefined();
    expect(back[`t${MAX_SAVED_TRACKS + 19}`]).toBe(100);
  });
});
