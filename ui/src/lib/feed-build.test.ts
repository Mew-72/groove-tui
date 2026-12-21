import { describe, expect, it } from 'vitest';
import type { LikedEntry, Playlist, RecentEntry, Track } from './ipc';
import {
  FEED_STALE_MS,
  artistKey,
  chunk,
  dedupeTracks,
  greeting,
  inkOn,
  isFirstRun,
  isStale,
  mixColor,
  mixName,
  mixSeeds,
  pickSeeds,
  primaryArtist,
  quickAccess,
  songKey,
} from './feed-build';

const t = (id: string, title = `Song ${id}`, artists = `Artist ${id}`): Track => ({
  id,
  title,
  artists,
  from_youtube: false,
});
const recent = (...tracks: Track[]): RecentEntry[] => tracks.map((track, i) => ({ track, played_at: 1000 - i }));
const liked = (...tracks: Track[]): LikedEntry[] => tracks.map((track, i) => ({ track, added_at: 1000 - i }));
const playlist = (id: string, tracks: Track[], updated_at: number): Playlist => ({
  id,
  name: `List ${id}`,
  created_at: 0,
  updated_at,
  tracks,
});

describe('greeting', () => {
  it('follows the hour', () => {
    expect(greeting(2)).toBe('Up late');
    expect(greeting(5)).toBe('Good morning');
    expect(greeting(11)).toBe('Good morning');
    expect(greeting(12)).toBe('Good afternoon');
    expect(greeting(17)).toBe('Good evening');
    expect(greeting(23)).toBe('Good night');
    expect(greeting(24 + 9)).toBe('Good morning');
  });
});

describe('isStale', () => {
  it('treats never-fetched and old results as stale', () => {
    expect(isStale(0, 5)).toBe(true);
    expect(isStale(1000, 1000 + FEED_STALE_MS - 1)).toBe(false);
    expect(isStale(1000, 1000 + FEED_STALE_MS)).toBe(true);
  });
});

describe('artists and keys', () => {
  it('takes the first credited artist', () => {
    expect(primaryArtist('Mira Vale, Juno Park')).toBe('Mira Vale');
    expect(primaryArtist('Mira Vale & Co')).toBe('Mira Vale');
    expect(primaryArtist('Mira Vale feat. Juno')).toBe('Mira Vale');
    expect(primaryArtist('')).toBe('');
    expect(artistKey('  Mira-Vale ')).toBe(artistKey('mira vale'));
  });
  it('matches the same song across uploads', () => {
    expect(songKey(t('a', 'Low Orbit (Official Video)', 'Mira Vale'))).toBe(songKey(t('b', 'low orbit', 'Mira Vale, X')));
    expect(songKey(t('a', '(Intro)', 'Mira'))).toBe('id:a');
  });
});

describe('dedupeTracks', () => {
  it('drops repeated ids and repeated songs, keeping the first', () => {
    const list = [t('1', 'One', 'A'), t('1', 'One', 'A'), t('2', 'One [Lyrics]', 'A'), t('3', 'Three', 'B')];
    expect(dedupeTracks(list).map((x) => x.id)).toEqual(['1', '3']);
  });
  it('honours an exclude list', () => {
    expect(dedupeTracks([t('1'), t('2')], ['1']).map((x) => x.id)).toEqual(['2']);
  });
});

describe('chunk', () => {
  it('builds columns of four', () => {
    expect(chunk([1, 2, 3, 4, 5, 6, 7, 8, 9])).toEqual([[1, 2, 3, 4], [5, 6, 7, 8], [9]]);
    expect(chunk([], 4)).toEqual([]);
    expect(chunk([1, 2], 0)).toEqual([[1], [2]]);
  });
});

describe('pickSeeds', () => {
  it('seeds picks with the last played song and "because" with another artist', () => {
    const s = pickSeeds(recent(t('1', 'A', 'Mira'), t('2', 'B', 'Mira'), t('3', 'C', 'Juno')), []);
    expect(s.picks?.id).toBe('1');
    expect(s.because?.id).toBe('3');
  });
  it('falls back to a liked song chosen by rand', () => {
    const l = liked(t('a'), t('b'), t('c'));
    expect(pickSeeds([], l, 0).picks?.id).toBe('a');
    expect(pickSeeds([], l, 0.99).picks?.id).toBe('c');
    expect(pickSeeds([], l, 0.5).because?.artists).not.toBe(pickSeeds([], l, 0.5).picks?.artists);
  });
  it('has no seeds without history', () => {
    expect(pickSeeds([], [])).toEqual({ picks: null, because: null });
  });
  it('leaves "because" empty when every song is by the same artist', () => {
    expect(pickSeeds(recent(t('1', 'A', 'Mira'), t('2', 'B', 'Mira')), []).because).toBeNull();
  });
});

describe('mixes', () => {
  it('names a mix after the artist, else the song', () => {
    expect(mixName(t('1', 'Low Orbit', 'Mira Vale, Juno'))).toBe('Mira Vale Mix');
    expect(mixName(t('1', 'Low Orbit', ''))).toBe('Low Orbit Radio');
  });
  it('makes one mix per artist, recent first, capped', () => {
    const r = recent(t('1', 'A', 'Mira'), t('2', 'B', 'Mira'), t('3', 'C', 'Juno'));
    const l = liked(t('4', 'D', 'Ode'), t('5', 'E', 'Juno'));
    const mixes = mixSeeds(r, l, 6);
    expect(mixes.map((m) => m.name)).toEqual(['Mira Mix', 'Juno Mix', 'Ode Mix']);
    expect(mixSeeds(r, l, 2)).toHaveLength(2);
  });
  it('gives each seed a stable colour and readable ink', () => {
    expect(mixColor('mira')).toBe(mixColor('mira'));
    expect(mixColor('mira')).toMatch(/^#[0-9a-f]{6}$/);
    expect(inkOn('#101010')).toBe('#ffffff');
    expect(inkOn('#f3ecdf')).toBe('#16131b');
  });
});

describe('quickAccess', () => {
  it('leads with Liked, then recent playlists, then recent songs, at most eight and even', () => {
    const items = quickAccess(
      liked(t('l1')),
      [playlist('old', [t('p1')], 1), playlist('new', [t('p2')], 9), playlist('empty', [], 99)],
      recent(t('r1'), t('r1'), t('r2'), t('r3'), t('r4'), t('r5'), t('r6'), t('r7')),
    );
    expect(items[0]?.kind).toBe('liked');
    expect(items.slice(1, 3).map((i) => i.key)).toEqual(['pl:new', 'pl:old']);
    expect(items).toHaveLength(8);
    expect(new Set(items.map((i) => i.key)).size).toBe(8);
  });
  it('trims an odd grid to an even one', () => {
    const items = quickAccess(liked(t('l1')), [], recent(t('r1'), t('r2')));
    expect(items).toHaveLength(2);
  });
  it('is empty with no library', () => {
    expect(quickAccess([], [], [])).toEqual([]);
  });
});

describe('isFirstRun', () => {
  it('is true only when nothing personal exists', () => {
    expect(isFirstRun([], [playlist('e', [], 0)], [])).toBe(true);
    expect(isFirstRun([], [playlist('p', [t('1')], 0)], [])).toBe(false);
    expect(isFirstRun([1], [], [])).toBe(false);
  });
});
