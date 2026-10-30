import { describe, expect, it } from 'vitest';
import { activeIndex, INTERLUDE_MIN_SECS, itemProgress, parseLrc, sungWords, toLyrics, type LyricItem } from './lyrics';

const lines = (items: LyricItem[]) => items.filter((i) => i.kind === 'line');

describe('parseLrc', () => {
  it('parses line-synced LRC and ignores metadata', () => {
    const r = parseLrc('[ar:Someone]\n[ti:Song]\n[00:01.00]First line\n[00:03.50]Second line\n');
    expect(r).not.toBeNull();
    const l = lines(r!.items);
    expect(l.map((x) => x.text)).toEqual(['First line', 'Second line']);
    expect(l[0]!.start).toBe(1);
    expect(l[0]!.end).toBe(3.5);
    expect(l[1]!.start).toBe(3.5);
    expect(r!.wordSynced).toBe(false);
  });

  it('accepts mm:ss, mm:ss.x, mm:ss.xxx and mm:ss:xx stamps', () => {
    const r = parseLrc('[00:01]a\n[00:02.5]b\n[00:03.250]c\n[00:04:10]d');
    expect(lines(r!.items).map((x) => x.start)).toEqual([1, 2.5, 3.25, 4.1]);
  });

  it('expands lines with several timestamps and keeps them sorted', () => {
    const r = parseLrc('[00:05.00][00:20.00]Chorus\n[00:10.00]Verse');
    const l = lines(r!.items);
    expect(l.map((x) => `${x.start}:${x.text}`)).toEqual(['5:Chorus', '10:Verse', '20:Chorus']);
  });

  it('applies [offset:] (positive shows lyrics earlier)', () => {
    const r = parseLrc('[offset:+500]\n[00:02.00]Line');
    expect(lines(r!.items)[0]!.start).toBe(1.5);
  });

  it('parses enhanced word timing', () => {
    const r = parseLrc('[00:01.00]<00:01.00>Hello <00:01.60>bright <00:02.20>world<00:03.00>\n[00:04.00]Next');
    expect(r!.wordSynced).toBe(true);
    const first = lines(r!.items)[0]!;
    expect(first.text).toBe('Hello bright world');
    expect(first.words!.map((w) => [w.text.trim(), w.start, w.end])).toEqual([
      ['Hello', 1, 1.6],
      ['bright', 1.6, 2.2],
      ['world', 2.2, 3],
    ]);
    expect(first.end).toBe(3);
  });

  it('inserts interludes for long gaps, including before the first line', () => {
    const r = parseLrc('[00:12.00]Late start\n[00:14.00]Short\n[00:40.00]After solo');
    const kinds = r!.items.map((i) => i.kind);
    expect(kinds).toEqual(['gap', 'line', 'line', 'gap', 'line']);
    const solo = r!.items[3]!;
    expect(solo.end).toBe(40);
    expect(solo.end - solo.start).toBeGreaterThanOrEqual(INTERLUDE_MIN_SECS);
    // The line before the gap does not stretch across it.
    expect(r!.items[2]!.end).toBeLessThan(25);
  });

  it('treats empty stamped lines as instrumental breaks', () => {
    const r = parseLrc('[00:01.00]One\n[00:03.00]\n[00:20.00]Two');
    expect(r!.items.map((i) => i.kind)).toEqual(['line', 'gap', 'line']);
  });

  it('marks parenthesised lines as background vocals', () => {
    const r = parseLrc('[00:01.00]Lead\n[00:02.00](ooh, ooh)');
    expect(lines(r!.items).map((x) => x.background)).toEqual([false, true]);
  });

  it('returns null without timestamps', () => {
    expect(parseLrc('just words\nno stamps')).toBeNull();
    expect(parseLrc('')).toBeNull();
  });
});

describe('toLyrics', () => {
  it('prefers synced lyrics', () => {
    expect(toLyrics({ synced_lrc: '[00:01.00]x', plain: 'x' })?.kind).toBe('synced');
  });
  it('falls back to plain text and collapses blank runs', () => {
    const l = toLyrics({ plain: 'a\n\n\n\nb\n\n', source: 'YouTube Music' });
    expect(l).toEqual({ kind: 'static', lines: ['a', '', 'b'], source: 'YouTube Music' });
  });
  it('returns null for nothing', () => {
    expect(toLyrics(null)).toBeNull();
    expect(toLyrics({ plain: '  \n ' })).toBeNull();
  });
});

describe('timing helpers', () => {
  const items = [{ start: 1 }, { start: 4 }, { start: 9 }];
  it('finds the active item', () => {
    expect(activeIndex(items, 0.5)).toBe(-1);
    expect(activeIndex(items, 1)).toBe(0);
    expect(activeIndex(items, 8.99)).toBe(1);
    expect(activeIndex(items, 100)).toBe(2);
    expect(activeIndex([], 3)).toBe(-1);
  });
  it('counts sung words and progress', () => {
    const words = [
      { text: 'a', start: 1, end: 2 },
      { text: 'b', start: 2, end: 3 },
    ];
    expect(sungWords(words, 0)).toBe(0);
    expect(sungWords(words, 2.1)).toBe(2);
    expect(itemProgress({ start: 10, end: 20 }, 15)).toBe(0.5);
    expect(itemProgress({ start: 10, end: 20 }, 30)).toBe(1);
  });
});
