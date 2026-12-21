import { describe, expect, it } from 'vitest';
import type { LikedEntry, Playlist, RecentEntry, Track } from './ipc';
import {
  filterHistory,
  isQueuePlaylist,
  loadChoice,
  loopText,
  matchesQuery,
  mosaicCovers,
  onRepeat,
  shareText,
  sortLiked,
  sortPlaylists,
  sourceUrl,
} from './library-view';

const t = (id: string, title = id, artists = 'A', cover: string | null = null, from_youtube = false): Track => ({
  id,
  title,
  artists,
  duration_secs: 100,
  cover_url: cover,
  from_youtube,
});
const pl = (id: string, name: string, created_at: number, updated_at: number, extra: Partial<Playlist> = {}): Playlist => ({
  id,
  name,
  created_at,
  updated_at,
  tracks: [],
  ...extra,
});

const NOW = new Date(2026, 10, 9, 15, 0).getTime();
const DAY = 86_400_000;

describe('sortLiked', () => {
  const liked: LikedEntry[] = [
    { track: t('1', 'banana', 'Zed'), added_at: 3 },
    { track: t('2', 'Apple', 'mona'), added_at: 1 },
    { track: t('3', 'cherry', 'Mona'), added_at: 2 },
  ];
  it('orders by recently added, title and artist (case-insensitive) without mutating', () => {
    expect(sortLiked(liked, 'added').map((e) => e.track.id)).toEqual(['1', '3', '2']);
    expect(sortLiked(liked, 'title').map((e) => e.track.id)).toEqual(['2', '1', '3']);
    // Same artist (Mona/mona) falls back to title.
    expect(sortLiked(liked, 'artist').map((e) => e.track.id)).toEqual(['2', '3', '1']);
    expect(liked.map((e) => e.track.id)).toEqual(['1', '2', '3']);
  });
});

describe('sortPlaylists / isQueuePlaylist', () => {
  const lists = [pl('a', 'beta', 1, 5), pl('b', 'Alpha', 3, 4), pl('c', 'gamma', 2, 9)];
  it('sorts by updated, created and name', () => {
    expect(sortPlaylists(lists, 'updated').map((p) => p.id)).toEqual(['c', 'a', 'b']);
    expect(sortPlaylists(lists, 'created').map((p) => p.id)).toEqual(['b', 'c', 'a']);
    expect(sortPlaylists(lists, 'name').map((p) => p.id)).toEqual(['b', 'a', 'c']);
  });
  it('detects saved queues by kind, or by the default name in older data', () => {
    expect(isQueuePlaylist(pl('q', 'Mine', 1, 1, { kind: 'queue' }))).toBe(true);
    expect(isQueuePlaylist(pl('u', 'Queue \u00b7 Nov 9', 1, 1, { kind: 'user' }))).toBe(false);
    expect(isQueuePlaylist(pl('o', 'Queue \u00b7 Nov 9', 1, 1))).toBe(true);
    expect(isQueuePlaylist(pl('o', 'Road trip', 1, 1))).toBe(false);
  });
});

describe('history', () => {
  const recent: RecentEntry[] = [
    { track: t('a', 'Low Orbit', 'Mara Vell'), played_at: NOW - 60_000 },
    { track: t('b', 'Paper Lanterns', 'Quiet Hours'), played_at: NOW - DAY },
    { track: t('c', 'Saltwater', 'Juno Park'), played_at: NOW - 3 * DAY },
    { track: t('d', 'Velvet', 'Neon'), played_at: NOW - 20 * DAY },
    { track: t('e', 'Old', 'Neon'), played_at: NOW - 60 * DAY },
  ];
  it('matches every word against title or artists', () => {
    expect(matchesQuery(recent[0]!.track, 'orbit mara')).toBe(true);
    expect(matchesQuery(recent[0]!.track, 'orbit juno')).toBe(false);
    expect(matchesQuery(recent[0]!.track, '   ')).toBe(true);
  });
  it('filters by range and query', () => {
    const ids = (q: string, r: Parameters<typeof filterHistory>[2]) => filterHistory(recent, q, r, NOW).map((e) => e.track.id);
    expect(ids('', 'all')).toEqual(['a', 'b', 'c', 'd', 'e']);
    expect(ids('', 'today')).toEqual(['a']);
    expect(ids('', 'yesterday')).toEqual(['b']);
    expect(ids('', 'week')).toEqual(['a', 'b', 'c']);
    expect(ids('', 'month')).toEqual(['a', 'b', 'c', 'd']);
    expect(ids('neon', 'all')).toEqual(['d', 'e']);
    expect(ids('neon', 'month')).toEqual(['d']);
  });
});

describe('onRepeat', () => {
  it('picks the most-played recent song with at least two plays, ties to the latest', () => {
    const recent: RecentEntry[] = [
      { track: t('a'), played_at: NOW - 1000, play_count: 1 },
      { track: t('b'), played_at: NOW - 2000, play_count: 3 },
      { track: t('c'), played_at: NOW - 500, play_count: 3 },
      { track: t('d'), played_at: NOW - 30 * DAY, play_count: 9 },
    ];
    expect(onRepeat(recent, NOW)).toEqual({ track: t('c'), plays: 3 });
  });
  it('is null when nothing repeats (older entries without a count are single plays)', () => {
    expect(onRepeat([{ track: t('a'), played_at: NOW }], NOW)).toBeNull();
    expect(onRepeat([], NOW)).toBeNull();
  });
});

describe('loopText', () => {
  const recent: RecentEntry[] = ['a', 'b', 'c', 'd', 'e'].map((id, i) => ({ track: t(id, id.toUpperCase()), played_at: NOW - i }));
  it('leads with the current song and skips its duplicate', () => {
    expect(loopText(recent, t('a', 'A'), (x) => x, 3)).toBe('Now playing: A \u2726 B \u2726 C \u2726 ');
  });
  it('shows only the latest plays when nothing is playing', () => {
    expect(loopText(recent, null, (x) => x.toLowerCase(), 2)).toBe('a \u2726 b \u2726 ');
    expect(loopText([], null)).toBe('');
  });
});

describe('playlist helpers', () => {
  it('uses a 2x2 mosaic only with four distinct covers', () => {
    const four = [t('1', '', '', 'u1'), t('2', '', '', 'u1'), t('3', '', '', 'u2'), t('4', '', '', null), t('5', '', '', 'u3'), t('6', '', '', 'u4'), t('7', '', '', 'u5')];
    expect(mosaicCovers(four)).toEqual(['u1', 'u2', 'u3', 'u4']);
    expect(mosaicCovers([t('1', '', '', 'u1'), t('2', '', '', 'u2')])).toEqual(['u1']);
    expect(mosaicCovers([t('1')])).toEqual([]);
  });
  it('builds source links and share text', () => {
    expect(sourceUrl(t('abc'))).toBe('https://music.youtube.com/watch?v=abc');
    expect(sourceUrl(t('a&b', 'x', 'y', null, true))).toBe('https://www.youtube.com/watch?v=a%26b');
    const text = shareText(pl('p', 'Mix', 1, 1, { tracks: [t('x', 'Song', 'Band'), t('y', 'Other', '')] }));
    expect(text.split('\n')).toEqual([
      'Mix (2 songs)',
      '1. Song - Band https://music.youtube.com/watch?v=x',
      '2. Other https://music.youtube.com/watch?v=y',
    ]);
  });
  it('loadChoice falls back when storage is missing or holds junk', () => {
    expect(loadChoice('k', ['a', 'b'] as const, 'a')).toBe('a');
  });
});
