/**
 * Pure library operations. They mirror the Rust backend (src-tauri/src/library.rs) exactly:
 * the mock backend uses them as its implementation and the store uses them for optimistic
 * updates, which the backend's returned `Library` then replaces.
 *
 * Every list is newest first. Functions never mutate their input.
 */
import { PLAYLIST_NAME_MAX, RECENT_MAX, type Library, type Playlist, type PlaylistKind, type Track } from './ipc';

export const EMPTY_LIBRARY: Library = { liked: [], playlists: [], recent: [] };

/** Trims and validates a playlist name; returns null when it is not usable. */
export function normalizeName(name: string): string | null {
  const trimmed = name.trim().replace(/\s+/g, ' ');
  if (!trimmed) return null;
  return [...trimmed].slice(0, PLAYLIST_NAME_MAX).join('');
}

export function isLiked(lib: Library, trackId: string): boolean {
  return lib.liked.some((e) => e.track.id === trackId);
}

export function setLiked(lib: Library, track: Track, liked: boolean, now: number): Library {
  const has = isLiked(lib, track.id);
  if (liked === has) return lib;
  const rest = lib.liked.filter((e) => e.track.id !== track.id);
  return { ...lib, liked: liked ? [{ track, added_at: now }, ...rest] : rest };
}

/** De-duplicates tracks by id, keeping the first occurrence. */
export function uniqueTracks(tracks: Track[]): Track[] {
  const seen = new Set<string>();
  return tracks.filter((t) => (seen.has(t.id) ? false : (seen.add(t.id), true)));
}

export function createPlaylist(
  lib: Library,
  id: string,
  name: string,
  tracks: Track[],
  now: number,
  kind: PlaylistKind = 'user',
): Library {
  const clean = normalizeName(name);
  if (!clean) throw new Error('A playlist needs a name');
  const playlist: Playlist = { id, name: clean, created_at: now, updated_at: now, tracks: uniqueTracks(tracks), kind };
  return { ...lib, playlists: [playlist, ...lib.playlists] };
}

function updatePlaylist(lib: Library, id: string, fn: (p: Playlist) => Playlist): Library {
  const index = lib.playlists.findIndex((p) => p.id === id);
  if (index < 0) throw new Error('That playlist no longer exists');
  const playlists = [...lib.playlists];
  playlists[index] = fn(playlists[index]!);
  return { ...lib, playlists };
}

export function renamePlaylist(lib: Library, id: string, name: string, now: number): Library {
  const clean = normalizeName(name);
  if (!clean) throw new Error('A playlist needs a name');
  return updatePlaylist(lib, id, (p) => ({ ...p, name: clean, updated_at: now }));
}

export function deletePlaylist(lib: Library, id: string): Library {
  if (!lib.playlists.some((p) => p.id === id)) throw new Error('That playlist no longer exists');
  return { ...lib, playlists: lib.playlists.filter((p) => p.id !== id) };
}

export function addToPlaylist(lib: Library, id: string, track: Track, now: number): Library {
  return updatePlaylist(lib, id, (p) =>
    p.tracks.some((t) => t.id === track.id) ? p : { ...p, tracks: [...p.tracks, track], updated_at: now },
  );
}

export function removeFromPlaylist(lib: Library, id: string, trackId: string, now: number): Library {
  return updatePlaylist(lib, id, (p) =>
    p.tracks.some((t) => t.id === trackId)
      ? { ...p, tracks: p.tracks.filter((t) => t.id !== trackId), updated_at: now }
      : p,
  );
}

/**
 * Moves the track with `trackId` to index `to` (clamped to the end). An absent track or an
 * unchanged slot returns the playlist untouched; `updated_at` moves only when the order did.
 */
export function moveInPlaylist(lib: Library, id: string, trackId: string, to: number, now: number): Library {
  return updatePlaylist(lib, id, (p) => {
    const from = p.tracks.findIndex((t) => t.id === trackId);
    if (from < 0) return p;
    const target = Math.max(0, Math.min(Math.trunc(to), p.tracks.length - 1));
    if (target === from) return p;
    const tracks = [...p.tracks];
    const [moved] = tracks.splice(from, 1);
    tracks.splice(target, 0, moved!);
    return { ...p, tracks, updated_at: now };
  });
}

/** Puts `track` at the top of Recent (moving an older entry and counting the replay), capped at RECENT_MAX. */
export function recordPlay(lib: Library, track: Track, now: number): Library {
  const prev = lib.recent.find((e) => e.track.id === track.id);
  const play_count = prev ? (prev.play_count ?? 1) + 1 : 1;
  const rest = lib.recent.filter((e) => e.track.id !== track.id);
  return { ...lib, recent: [{ track, played_at: now, play_count }, ...rest].slice(0, RECENT_MAX) };
}

export function clearRecent(lib: Library): Library {
  return lib.recent.length === 0 ? lib : { ...lib, recent: [] };
}

/** Accepts anything shaped like a Library (e.g. from storage); drops malformed parts. */
export function sanitizeLibrary(raw: unknown): Library {
  if (!raw || typeof raw !== 'object') return EMPTY_LIBRARY;
  const r = raw as Record<string, unknown>;
  const isTrack = (t: unknown): t is Track =>
    !!t && typeof t === 'object' && typeof (t as Track).id === 'string' && typeof (t as Track).title === 'string';
  const arr = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
  return {
    liked: arr(r.liked).filter(
      (e): e is Library['liked'][number] => isTrack((e as { track?: unknown })?.track) && typeof (e as { added_at?: unknown }).added_at === 'number',
    ),
    playlists: arr(r.playlists)
      .filter((p): p is Playlist => !!p && typeof (p as Playlist).id === 'string' && typeof (p as Playlist).name === 'string')
      .map((p) => ({ ...p, tracks: arr(p.tracks).filter(isTrack) })),
    recent: arr(r.recent)
      .filter(
        (e): e is Library['recent'][number] =>
          isTrack((e as { track?: unknown })?.track) && typeof (e as { played_at?: unknown }).played_at === 'number',
      )
      .slice(0, RECENT_MAX),
  };
}
