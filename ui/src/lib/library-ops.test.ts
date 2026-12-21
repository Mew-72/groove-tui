import { describe, expect, it } from 'vitest';
import { RECENT_MAX, type Track } from './ipc';
import {
  EMPTY_LIBRARY,
  addToPlaylist,
  clearRecent,
  createPlaylist,
  deletePlaylist,
  isLiked,
  moveInPlaylist,
  normalizeName,
  recordPlay,
  removeFromPlaylist,
  renamePlaylist,
  sanitizeLibrary,
  setLiked,
} from './library-ops';

const t = (id: string): Track => ({ id, title: id, artists: 'A', duration_secs: 100, cover_url: null, from_youtube: false });

describe('library-ops', () => {
  it('likes newest first and is idempotent', () => {
    let lib = setLiked(EMPTY_LIBRARY, t('a'), true, 1);
    lib = setLiked(lib, t('b'), true, 2);
    expect(lib.liked.map((e) => e.track.id)).toEqual(['b', 'a']);
    expect(setLiked(lib, t('a'), true, 3)).toBe(lib);
    lib = setLiked(lib, t('a'), false, 4);
    expect(isLiked(lib, 'a')).toBe(false);
    expect(lib.liked).toHaveLength(1);
  });

  it('normalizes playlist names', () => {
    expect(normalizeName('  Road   trip ')).toBe('Road trip');
    expect(normalizeName('   ')).toBeNull();
    expect(normalizeName('x'.repeat(200))).toHaveLength(80);
  });

  it('creates playlists newest first with unique tracks', () => {
    let lib = createPlaylist(EMPTY_LIBRARY, 'p1', 'One', [t('a'), t('a'), t('b')], 1);
    lib = createPlaylist(lib, 'p2', 'Two', [], 2);
    expect(lib.playlists.map((p) => p.id)).toEqual(['p2', 'p1']);
    expect(lib.playlists[1]!.tracks.map((x) => x.id)).toEqual(['a', 'b']);
    expect(() => createPlaylist(lib, 'p3', ' ', [], 3)).toThrow();
  });

  it('adds without duplicates, removes, renames and deletes', () => {
    let lib = createPlaylist(EMPTY_LIBRARY, 'p', 'Mix', [], 1);
    lib = addToPlaylist(lib, 'p', t('a'), 2);
    lib = addToPlaylist(lib, 'p', t('b'), 3);
    lib = addToPlaylist(lib, 'p', t('a'), 4);
    expect(lib.playlists[0]!.tracks.map((x) => x.id)).toEqual(['a', 'b']);
    expect(lib.playlists[0]!.updated_at).toBe(3);
    lib = removeFromPlaylist(lib, 'p', 'a', 5);
    expect(lib.playlists[0]!.tracks.map((x) => x.id)).toEqual(['b']);
    lib = renamePlaylist(lib, 'p', 'New', 6);
    expect(lib.playlists[0]!.name).toBe('New');
    expect(() => addToPlaylist(lib, 'nope', t('c'), 7)).toThrow();
    lib = deletePlaylist(lib, 'p');
    expect(lib.playlists).toHaveLength(0);
  });

  it('records plays de-duplicated and capped', () => {
    let lib = recordPlay(EMPTY_LIBRARY, t('a'), 1);
    lib = recordPlay(lib, t('b'), 2);
    lib = recordPlay(lib, t('a'), 3);
    expect(lib.recent.map((e) => [e.track.id, e.played_at])).toEqual([
      ['a', 3],
      ['b', 2],
    ]);
    for (let i = 0; i < RECENT_MAX + 10; i++) lib = recordPlay(lib, t(`x${i}`), 10 + i);
    expect(lib.recent).toHaveLength(RECENT_MAX);
    expect(clearRecent(lib).recent).toHaveLength(0);
  });

  it('counts replays in Recent (older entries without a count read as 1)', () => {
    let lib = recordPlay(EMPTY_LIBRARY, t('a'), 1);
    lib = recordPlay(lib, t('a'), 2);
    expect(lib.recent[0]!.play_count).toBe(2);
    lib = { ...lib, recent: [{ track: t('b'), played_at: 3 }, ...lib.recent] };
    lib = recordPlay(lib, t('b'), 4);
    expect(lib.recent.map((e) => [e.track.id, e.play_count])).toEqual([
      ['b', 2],
      ['a', 2],
    ]);
  });

  it('creates queue-kind playlists and defaults to user', () => {
    let lib = createPlaylist(EMPTY_LIBRARY, 'q', 'Queue', [t('a')], 1, 'queue');
    lib = createPlaylist(lib, 'u', 'Mine', [], 2);
    expect(lib.playlists.map((p) => p.kind)).toEqual(['user', 'queue']);
  });

  it('moves a track inside a playlist, clamped, bumping updated_at only on change', () => {
    let lib = createPlaylist(EMPTY_LIBRARY, 'p', 'Mix', [t('a'), t('b'), t('c')], 1);
    lib = moveInPlaylist(lib, 'p', 'c', 0, 2);
    expect(lib.playlists[0]!.tracks.map((x) => x.id)).toEqual(['c', 'a', 'b']);
    expect(lib.playlists[0]!.updated_at).toBe(2);
    lib = moveInPlaylist(lib, 'p', 'c', 99, 3);
    expect(lib.playlists[0]!.tracks.map((x) => x.id)).toEqual(['a', 'b', 'c']);
    const same = moveInPlaylist(lib, 'p', 'c', 2, 4);
    expect(same.playlists[0]).toBe(lib.playlists[0]);
    expect(moveInPlaylist(lib, 'p', 'zzz', 0, 5).playlists[0]).toBe(lib.playlists[0]);
    expect(() => moveInPlaylist(lib, 'nope', 'a', 0, 6)).toThrow();
  });

  it('sanitizes stored data', () => {
    expect(sanitizeLibrary(null)).toEqual(EMPTY_LIBRARY);
    const lib = sanitizeLibrary({
      liked: [{ track: t('a'), added_at: 1 }, { track: {}, added_at: 2 }, 'junk'],
      playlists: [{ id: 'p', name: 'P', created_at: 1, updated_at: 1, tracks: [t('b'), null] }, { name: 'no id' }],
      recent: 'nope',
    });
    expect(lib.liked).toHaveLength(1);
    expect(lib.playlists).toHaveLength(1);
    expect(lib.playlists[0]!.tracks).toHaveLength(1);
    expect(lib.recent).toEqual([]);
  });
});
