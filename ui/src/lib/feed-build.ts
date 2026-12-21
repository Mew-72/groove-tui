/**
 * Pure building blocks of the Home feed: greeting, de-duplication, radio seeds, mix naming and
 * colour, quick-access tiles and quick-pick columns. No DOM and no stores, so it is unit-tested.
 */
import type { LikedEntry, Playlist, RecentEntry, Track } from './ipc';
import { hexToRgb, hslToRgb, luminance, rgbToHex } from './palette';

/** A feed shelf result is reused for this long before Home fetches it again. */
export const FEED_STALE_MS = 30 * 60 * 1000;

/** True when a result fetched at `at` (unix ms, 0 = never) should be fetched again at `now`. */
export function isStale(at: number, now: number, maxAge = FEED_STALE_MS): boolean {
  return at <= 0 || now - at >= maxAge;
}

/** Time-of-day greeting for a local hour (0-23). */
export function greeting(hour: number): string {
  const h = ((Math.floor(hour) % 24) + 24) % 24;
  if (h < 5) return 'Up late';
  if (h < 12) return 'Good morning';
  if (h < 17) return 'Good afternoon';
  if (h < 22) return 'Good evening';
  return 'Good night';
}

/** The first artist of a joined "A, B & C" credit, trimmed. Empty when unknown. */
export function primaryArtist(artists: string | null | undefined): string {
  if (!artists) return '';
  const first = artists.split(/,|&|\sfeat\.?\s|\sft\.?\s/i)[0] ?? '';
  return first.trim();
}

/** Case- and punctuation-insensitive key for one artist name. */
export function artistKey(artists: string | null | undefined): string {
  return primaryArtist(artists)
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, '');
}

/** Same song, whatever the id: lower-cased title (bracketed extras dropped) + primary artist. */
export function songKey(t: Pick<Track, 'id' | 'title' | 'artists'>): string {
  const title = (t.title ?? '')
    .toLowerCase()
    .replace(/\s*[([].*?[)\]]\s*/g, ' ')
    .replace(/[^\p{L}\p{N}]+/gu, '');
  return title ? `${title}|${artistKey(t.artists)}` : `id:${t.id}`;
}

/** Drops repeats by id and by song key (an upload and the official song), keeping the first. */
export function dedupeTracks(tracks: readonly Track[], exclude: Iterable<string> = []): Track[] {
  const ids = new Set<string>(exclude);
  const keys = new Set<string>();
  const out: Track[] = [];
  for (const t of tracks) {
    if (!t || ids.has(t.id)) continue;
    const key = songKey(t);
    if (keys.has(key)) continue;
    ids.add(t.id);
    keys.add(key);
    out.push(t);
  }
  return out;
}

/** Splits `items` into columns of `size` (the last one may be shorter). */
export function chunk<T>(items: readonly T[], size = 4): T[][] {
  const n = Math.max(1, Math.floor(size));
  const out: T[][] = [];
  for (let i = 0; i < items.length; i += n) out.push(items.slice(i, i + n));
  return out;
}

export interface FeedSeeds {
  /** Seeds "Quick picks": the last played song, else a liked one. */
  picks: Track | null;
  /** Seeds "Because you listened to": a recent song by another artist. */
  because: Track | null;
}

/**
 * Chooses the radio seeds. `rand` is a 0..1 value used only when there is no history and a
 * liked song has to be picked (the caller keeps it for the session so the pick stays put).
 */
export function pickSeeds(recent: readonly RecentEntry[], liked: readonly LikedEntry[], rand = 0): FeedSeeds {
  const played = recent.map((e) => e.track);
  const loved = liked.map((e) => e.track);
  let picks: Track | null = played[0] ?? null;
  if (!picks && loved.length > 0) {
    const i = Math.min(loved.length - 1, Math.max(0, Math.floor(rand * loved.length)));
    picks = loved[i] ?? null;
  }
  if (!picks) return { picks: null, because: null };
  const key = artistKey(picks.artists);
  const other = (t: Track) => t.id !== picks!.id && artistKey(t.artists) !== key && artistKey(t.artists) !== '';
  const because = played.slice(1).find(other) ?? loved.find(other) ?? null;
  return { picks, because };
}

export interface MixSeed {
  /** Stable key (the artist key, or the track id when the artist is unknown). */
  key: string;
  name: string;
  /** Who it is built around, for the card's small print. */
  artist: string;
  seed: Track;
  /** Fallback colour until the seed cover's palette is read. */
  color: string;
}

/** FNV-1a 32-bit hash, so a seed always gets the same fallback colour. */
function hash32(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h >>> 0;
}

/** A deep, saturated poster colour derived from `key` (hex). */
export function mixColor(key: string): string {
  const h = hash32(key || 'groove33');
  return rgbToHex(hslToRgb(h % 360, 0.55 + ((h >>> 9) % 20) / 100, 0.34 + ((h >>> 17) % 12) / 100));
}

/** Readable text colour (white or near-black ink) on a background hex colour. */
export function inkOn(bg: string): string {
  return luminance(hexToRgb(bg)) > 0.32 ? '#16131b' : '#ffffff';
}

/** Card name for a mix built around `seed`. */
export function mixName(seed: Pick<Track, 'title' | 'artists'>): string {
  const artist = primaryArtist(seed.artists);
  if (artist) return `${artist} Mix`;
  return `${seed.title.trim() || 'Untitled'} Radio`;
}

/** Up to `max` mixes, one per artist, from recent plays first, then liked songs. */
export function mixSeeds(recent: readonly RecentEntry[], liked: readonly LikedEntry[], max = 6): MixSeed[] {
  const out: MixSeed[] = [];
  const seen = new Set<string>();
  for (const t of [...recent.map((e) => e.track), ...liked.map((e) => e.track)]) {
    if (out.length >= max) break;
    if (!t) continue;
    const key = artistKey(t.artists) || `id:${t.id}`;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push({ key, name: mixName(t), artist: primaryArtist(t.artists), seed: t, color: mixColor(key) });
  }
  return out;
}

export type QuickItem =
  | { kind: 'liked'; key: 'liked'; count: number; tracks: Track[] }
  | { kind: 'playlist'; key: string; playlist: Playlist }
  | { kind: 'track'; key: string; track: Track };

/**
 * The quick-access grid: Liked songs, the most recently changed playlists, then recent songs,
 * at most `max` tiles. A full grid is trimmed to an even count so two columns stay square.
 */
export function quickAccess(
  liked: readonly LikedEntry[],
  playlists: readonly Playlist[],
  recent: readonly RecentEntry[],
  max = 8,
): QuickItem[] {
  const out: QuickItem[] = [];
  if (liked.length > 0) out.push({ kind: 'liked', key: 'liked', count: liked.length, tracks: liked.map((e) => e.track) });
  const lists = [...playlists].filter((p) => p.tracks.length > 0).sort((a, b) => b.updated_at - a.updated_at);
  for (const p of lists.slice(0, 4)) {
    if (out.length >= max) break;
    out.push({ kind: 'playlist', key: `pl:${p.id}`, playlist: p });
  }
  for (const t of dedupeTracks(recent.map((e) => e.track))) {
    if (out.length >= max) break;
    out.push({ kind: 'track', key: `t:${t.id}`, track: t });
  }
  if (out.length > 2 && out.length % 2 === 1) out.pop();
  return out;
}

/** True when there is nothing personal to build shelves from (first run). */
export function isFirstRun(liked: readonly unknown[], playlists: readonly Playlist[], recent: readonly unknown[]): boolean {
  return liked.length === 0 && recent.length === 0 && playlists.every((p) => p.tracks.length === 0);
}

/** "Shelf title" scroll anchor id. */
export function shelfId(name: string): string {
  return `shelf-${name}`;
}
