/**
 * Pure view helpers for the Library page: sorting, history filtering, the "Lately on repeat"
 * pick, the Recent marquee text, playlist mosaics and share text. No clock reads and no
 * storage access except the small guarded `loadChoice` / `saveChoice` pair.
 */
import type { LikedEntry, Playlist, RecentEntry, Track } from './ipc';
import { calendarDaysAgo } from './library-format';

// ---- sorting ---------------------------------------------------------------------------

export type LikedSort = 'added' | 'title' | 'artist';
export const LIKED_SORTS: LikedSort[] = ['added', 'title', 'artist'];
export const LIKED_SORT_LABELS: Record<LikedSort, string> = {
  added: 'Recently added',
  title: 'Title',
  artist: 'Artist',
};

export type PlaylistSort = 'updated' | 'created' | 'name';
export const PLAYLIST_SORTS: PlaylistSort[] = ['updated', 'created', 'name'];
export const PLAYLIST_SORT_LABELS: Record<PlaylistSort, string> = {
  updated: 'Recently updated',
  created: 'Recently created',
  name: 'Name',
};

const collator = new Intl.Collator(undefined, { sensitivity: 'base', numeric: true });

/** Liked entries in the chosen order. 'added' keeps the stored newest-first order. Never mutates. */
export function sortLiked(entries: readonly LikedEntry[], sort: LikedSort): LikedEntry[] {
  const list = [...entries];
  if (sort === 'added') return list.sort((a, b) => b.added_at - a.added_at);
  const key = sort === 'title' ? (e: LikedEntry) => e.track.title : (e: LikedEntry) => e.track.artists;
  return list.sort((a, b) => collator.compare(key(a), key(b)) || collator.compare(a.track.title, b.track.title));
}

/** Playlists in the chosen order (stable for ties). Never mutates. */
export function sortPlaylists(playlists: readonly Playlist[], sort: PlaylistSort): Playlist[] {
  const list = [...playlists];
  switch (sort) {
    case 'updated':
      return list.sort((a, b) => b.updated_at - a.updated_at);
    case 'created':
      return list.sort((a, b) => b.created_at - a.created_at);
    case 'name':
      return list.sort((a, b) => collator.compare(a.name, b.name));
  }
}

/** A playlist saved from the play queue. Older data has no `kind`; fall back to the default name. */
export function isQueuePlaylist(p: Playlist): boolean {
  if (p.kind) return p.kind === 'queue';
  return /^Queue \u00b7 /.test(p.name);
}

// ---- history ---------------------------------------------------------------------------

export type HistoryRange = 'all' | 'today' | 'yesterday' | 'week' | 'month';
export const HISTORY_RANGES: HistoryRange[] = ['all', 'today', 'yesterday', 'week', 'month'];
export const HISTORY_RANGE_LABELS: Record<HistoryRange, string> = {
  all: 'All time',
  today: 'Today',
  yesterday: 'Yesterday',
  week: 'Last 7 days',
  month: 'Last 30 days',
};

function inRange(playedAt: number, range: HistoryRange, now: number): boolean {
  if (range === 'all') return true;
  const days = calendarDaysAgo(playedAt, now);
  switch (range) {
    case 'today':
      return days <= 0;
    case 'yesterday':
      return days === 1;
    case 'week':
      return days < 7;
    case 'month':
      return days < 30;
  }
}

/** Case-insensitive match on title or artists, every word must appear. */
export function matchesQuery(track: Track, query: string): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const hay = `${track.title} ${track.artists}`.toLowerCase();
  return words.every((w) => hay.includes(w));
}

/** History entries matching a text query and a date range, order preserved. */
export function filterHistory(
  entries: readonly RecentEntry[],
  query: string,
  range: HistoryRange,
  now: number,
): RecentEntry[] {
  return entries.filter((e) => inRange(e.played_at, range, now) && matchesQuery(e.track, query));
}

/** Plays of an entry (older data has no count = 1). */
export function playsOf(entry: RecentEntry): number {
  return Math.max(1, entry.play_count ?? 1);
}

/**
 * "Lately on repeat": the most-played song in Recent over the last `windowDays` days, needing at
 * least two plays; ties go to the one played most recently. Null when nothing repeats.
 */
export function onRepeat(
  recent: readonly RecentEntry[],
  now: number,
  windowDays = 14,
): { track: Track; plays: number } | null {
  let best: RecentEntry | null = null;
  for (const e of recent) {
    if (playsOf(e) < 2 || calendarDaysAgo(e.played_at, now) >= windowDays) continue;
    if (!best || playsOf(e) > playsOf(best) || (playsOf(e) === playsOf(best) && e.played_at > best.played_at)) {
      best = e;
    }
  }
  return best ? { track: best.track, plays: playsOf(best) } : null;
}

/**
 * Text for the Recent marquee: the song playing now first (labelled), then the latest plays,
 * without repeating the current song. Empty when there is nothing to show.
 */
export function loopText(
  recent: readonly RecentEntry[],
  current: Track | null,
  clean: (title: string) => string = (t) => t,
  max = 4,
): string {
  const sep = ' \u2726 ';
  const parts: string[] = [];
  if (current) parts.push(`Now playing: ${clean(current.title)}`);
  for (const e of recent) {
    if (parts.length >= max) break;
    if (current && e.track.id === current.id) continue;
    parts.push(clean(e.track.title));
  }
  return parts.length ? parts.join(sep) + sep : '';
}

// ---- playlists -------------------------------------------------------------------------

/**
 * Covers for a playlist tile: four distinct album arts make a 2x2 mosaic; fewer give a single
 * cover (the first); none gives an empty list (placeholder art).
 */
export function mosaicCovers(tracks: readonly Track[]): string[] {
  const seen: string[] = [];
  for (const t of tracks) {
    const url = t.cover_url?.trim();
    if (url && !seen.includes(url)) seen.push(url);
    if (seen.length === 4) return seen;
  }
  return seen.slice(0, 1);
}

/** The page a song came from: YouTube Music for songs, YouTube for videos. */
export function sourceUrl(track: Track): string {
  const id = encodeURIComponent(track.id);
  return track.from_youtube ? `https://www.youtube.com/watch?v=${id}` : `https://music.youtube.com/watch?v=${id}`;
}

/** Plain-text share for a playlist: its name, then one numbered line per song with its link. */
export function shareText(p: Playlist): string {
  const lines = p.tracks.map((t, i) => `${i + 1}. ${t.title}${t.artists ? ` - ${t.artists}` : ''} ${sourceUrl(t)}`);
  const count = `${p.tracks.length} ${p.tracks.length === 1 ? 'song' : 'songs'}`;
  return [`${p.name} (${count})`, ...lines].join('\n');
}

// ---- persisted choices -----------------------------------------------------------------

export function loadChoice<T extends string>(key: string, allowed: readonly T[], fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    if (raw && (allowed as readonly string[]).includes(raw)) return raw as T;
  } catch {
    /* storage unavailable */
  }
  return fallback;
}

export function saveChoice(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* ignore */
  }
}
