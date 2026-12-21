import { describe, expect, it } from 'vitest';
import { chainKey, coverAt, coverChain, LoadedSet, pixelSize, retryDelay, startStep, ytimgHqDefault } from './cover';

const GG = 'https://lh3.googleusercontent.com/abc123=w544-h544-l90-rj';
const GG_NOSIZE = 'https://yt3.googleusercontent.com/ytc/AIdef456';
const YT = 'https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg';
const YT_WEBP = 'https://i.ytimg.com/vi_webp/dQw4w9WgXcQ/maxresdefault.webp';
const YT_QS = 'https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg?sqp=xyz&rs=abc';

describe('pixelSize', () => {
  it('scales by dpr and rounds up', () => {
    expect(pixelSize(42, 1)).toBe(42);
    expect(pixelSize(42, 2)).toBe(84);
    expect(pixelSize(40, 1.5)).toBe(60);
    expect(pixelSize(41, 2)).toBe(82);
  });
  it('clamps to [32, 1080] and defaults a bad dpr to 1', () => {
    expect(pixelSize(10, 1)).toBe(32);
    expect(pixelSize(2000, 1)).toBe(1080);
    expect(pixelSize(50, 0)).toBe(50);
    expect(pixelSize(50, Number.NaN)).toBe(50);
  });
});

describe('coverAt — googleusercontent / ggpht', () => {
  it('replaces an existing sizing segment', () => {
    expect(coverAt(GG, 120, 1)).toBe('https://lh3.googleusercontent.com/abc123=w120-h120-l90-rj');
  });
  it('appends a sizing segment when none is present', () => {
    expect(coverAt(GG_NOSIZE, 60, 1)).toBe('https://yt3.googleusercontent.com/ytc/AIdef456=w60-h60-l90-rj');
  });
  it('honours devicePixelRatio', () => {
    expect(coverAt(GG, 60, 2)).toBe('https://lh3.googleusercontent.com/abc123=w120-h120-l90-rj');
  });
});

describe('coverAt — i.ytimg', () => {
  it('uses mqdefault for small sizes', () => {
    expect(coverAt(YT, 42, 1)).toBe('https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg');
    expect(coverAt(YT, 60, 2)).toBe('https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg');
  });
  it('uses hqdefault for medium sizes', () => {
    expect(coverAt(YT, 200, 1)).toBe('https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg');
  });
  it('handles vi_webp paths and query strings', () => {
    expect(coverAt(YT_WEBP, 42, 1)).toBe('https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg');
    expect(coverAt(YT_QS, 300, 1)).toBe('https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg');
  });
});

describe('coverAt — passthrough', () => {
  it('returns unknown hosts unchanged', () => {
    expect(coverAt('https://example.com/a.jpg', 100, 1)).toBe('https://example.com/a.jpg');
  });
  it('returns empty for nullish and unparseable input', () => {
    expect(coverAt(null, 100)).toBe('');
    expect(coverAt(undefined, 100)).toBe('');
    expect(coverAt('not a url', 100, 1)).toBe('not a url');
  });
});

describe('ytimgHqDefault', () => {
  it('rewrites i.ytimg urls to hqdefault', () => {
    expect(ytimgHqDefault(YT)).toBe('https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg');
    expect(ytimgHqDefault(YT_WEBP)).toBe('https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg');
  });
  it('returns null for non-ytimg urls', () => {
    expect(ytimgHqDefault(GG)).toBeNull();
    expect(ytimgHqDefault(null)).toBeNull();
  });
});

describe('coverChain', () => {
  it('is sized -> original -> hqdefault for i.ytimg, de-duplicated', () => {
    expect(coverChain(YT, 42, 1)).toEqual([
      'https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg',
      'https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg',
      'https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg',
    ]);
  });
  it('is sized -> original for googleusercontent', () => {
    expect(coverChain(GG, 120, 1)).toEqual([
      'https://lh3.googleusercontent.com/abc123=w120-h120-l90-rj',
      GG,
    ]);
  });
  it('collapses to one entry when sized === original', () => {
    expect(coverChain('https://example.com/a.jpg', 100, 1)).toEqual(['https://example.com/a.jpg']);
  });
  it('is empty for nullish input', () => {
    expect(coverChain(null, 100)).toEqual([]);
  });
  it('gives equal keys for equal urls even though each call returns a new array', () => {
    const a = coverChain(YT, 42, 1);
    const b = coverChain(YT, 42, 1);
    expect(a).not.toBe(b);
    expect(chainKey(a)).toBe(chainKey(b));
    expect(chainKey(coverChain(GG, 42, 1))).not.toBe(chainKey(a));
  });
});

describe('LoadedSet', () => {
  it('tracks, forgets and ignores empty srcs', () => {
    const s = new LoadedSet();
    s.add('a');
    s.add('');
    s.add(null);
    expect(s.has('a')).toBe(true);
    expect(s.has('')).toBe(false);
    expect(s.size).toBe(1);
    s.delete('a');
    expect(s.has('a')).toBe(false);
  });
  it('evicts the least recently added past max', () => {
    const s = new LoadedSet(2);
    s.add('a');
    s.add('b');
    s.add('a'); // refresh a
    s.add('c'); // evicts b
    expect(s.has('a')).toBe(true);
    expect(s.has('b')).toBe(false);
    expect(s.has('c')).toBe(true);
    expect(s.size).toBe(2);
  });
});

describe('startStep', () => {
  it('starts at the first known-good src, else 0', () => {
    const s = new LoadedSet();
    expect(startStep(['x', 'y', 'z'], s)).toBe(0);
    s.add('y');
    expect(startStep(['x', 'y', 'z'], s)).toBe(1);
    expect(startStep([], s)).toBe(0);
  });
});

describe('retryDelay', () => {
  it('backs off then gives up', () => {
    expect(retryDelay(0)).toBe(1200);
    expect(retryDelay(1)).toBe(4000);
    expect(retryDelay(2)).toBeNull();
    expect(retryDelay(-1)).toBeNull();
  });
});
