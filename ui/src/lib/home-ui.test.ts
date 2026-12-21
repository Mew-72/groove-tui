import { describe, expect, it } from 'vitest';
import { menuPosition, nextMenuIndex } from './menu-position';
import { countLabel, expandLabel, resultKind, sliceSections } from './search-view';
import { GROUP_ORDER, SHORTCUTS, groupShortcuts, keysText } from './shortcut-list';

const nums = (n: number) => Array.from({ length: n }, (_, i) => i);

describe('sliceSections', () => {
  const base = { songs: nums(6), videos: nums(3), showSongs: true, showVideos: true, expanded: false, collapsed: 4 };

  it('caps each section and counts the folded rows', () => {
    const v = sliceSections(base);
    expect(v.songs).toHaveLength(4);
    expect(v.videos).toHaveLength(3);
    expect(v.hidden).toBe(2);
  });

  it('shows everything when expanded', () => {
    const v = sliceSections({ ...base, expanded: true });
    expect(v.songs).toHaveLength(6);
    expect(v.hidden).toBe(0);
  });

  it('ignores switched-off sections', () => {
    const v = sliceSections({ ...base, showSongs: false });
    expect(v.songs).toHaveLength(0);
    expect(v.hidden).toBe(0);
  });
});

describe('labels', () => {
  it('describes the expand pill', () => {
    expect(expandLabel(false, 3)).toBe('Show all results (+3)');
    expect(expandLabel(false, 0)).toBe('Show all results');
    expect(expandLabel(true, 0)).toBe('Show fewer results');
  });
  it('names the kind and count', () => {
    expect(resultKind({ from_youtube: true })).toBe('video');
    expect(resultKind({ from_youtube: false })).toBe('song');
    expect(countLabel(1, 'song')).toBe('1 song');
    expect(countLabel(2, 'video')).toBe('2 videos');
  });
});

describe('menuPosition', () => {
  const vp = { width: 1000, height: 800 };
  const menu = { width: 240, height: 300 };

  it('opens below, right-aligned to the trigger', () => {
    expect(menuPosition({ top: 100, bottom: 136, left: 500, right: 536 }, menu, vp)).toEqual({ top: 142, left: 296 });
  });
  it('flips above near the bottom edge', () => {
    expect(menuPosition({ top: 700, bottom: 736, left: 500, right: 536 }, menu, vp).top).toBe(394);
  });
  it('clamps to the left margin', () => {
    expect(menuPosition({ top: 100, bottom: 136, left: 10, right: 46 }, menu, vp).left).toBe(8);
  });
});

describe('nextMenuIndex', () => {
  it('wraps with arrows and jumps with Home/End', () => {
    expect(nextMenuIndex(2, 3, 'ArrowDown')).toBe(0);
    expect(nextMenuIndex(0, 3, 'ArrowUp')).toBe(2);
    expect(nextMenuIndex(-1, 3, 'ArrowDown')).toBe(0);
    expect(nextMenuIndex(1, 3, 'End')).toBe(2);
    expect(nextMenuIndex(1, 3, 'Home')).toBe(0);
    expect(nextMenuIndex(1, 3, 'x')).toBeNull();
    expect(nextMenuIndex(0, 0, 'ArrowDown')).toBeNull();
  });
});

describe('shortcut list', () => {
  it('groups every shortcut in order', () => {
    const groups = groupShortcuts();
    expect(groups.map((g) => g.group)).toEqual(GROUP_ORDER);
    expect(groups.flatMap((g) => g.items)).toHaveLength(SHORTCUTS.length);
  });
  it('formats key text on one line', () => {
    expect(keysText({ keys: ['Shift', '←', '→'], action: '', group: 'Playback' })).toBe('Shift + ← / →');
    expect(keysText({ keys: ['PgUp', 'PgDn'], action: '', group: 'Navigation' })).toBe('PgUp / PgDn');
    expect(keysText({ keys: ['M'], action: '', group: 'Playback' })).toBe('M');
  });
  it('documents the help key', () => {
    expect(SHORTCUTS.some((s) => s.keys.includes('?'))).toBe(true);
  });
});
