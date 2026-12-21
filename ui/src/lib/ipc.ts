/**
 * Typed IPC contract between the UI and the Rust backend.
 *
 * The UI owns these types; the Tauri commands and events must match them.
 * Field names are snake_case because they are serialized straight from Rust structs.
 *
 * Commands (Tauri `invoke`, argument object in parentheses):
 *   search      ({ query: string })  -> Track[]   songs first, then YouTube-only videos
 *   play        ({ track: Track })   -> void
 *   pause       ()                   -> void
 *   resume      ()                   -> void
 *   seek        ({ secs: number })   -> void
 *   set_volume  ({ volume: number }) -> void      0..1
 *   next        ()                   -> void
 *   previous    ()                   -> void
 *   enqueue     ({ track: Track })   -> void
 *   get_lyrics  ({ track: Track })   -> LyricsPayload | null   null = no lyrics found
 *   set_queue   ({ tracks: Track[] })-> void      replaces the UPCOMING queue (contract v2)
 *   set_repeat  ({ mode: RepeatMode })-> void     'off' | 'all' | 'one'    (contract v2)
 *   get_state   ()                   -> PlayerSnapshot   resync after a webview reload (contract v2)
 *
 * Lyrics: the UI parses LRC itself (lyrics.ts). Suggested sources, best first: LRCLIB
 * (https://lrclib.net/api/get?track_name=..&artist_name=..&duration=..), which returns
 * `syncedLyrics` / `plainLyrics` as LRC with no key; then YouTube Music's lyrics tab (plain).
 * Enhanced LRC (`<mm:ss.xx>` word stamps) gives word-by-word karaoke highlighting.
 *
 * A failing command should reject with an `IpcError` ({ kind, message }) or a plain string.
 *
 * Events (Tauri `emit`):
 *   player://state     PlayerStateEvent
 *   player://position  PositionEvent    about 20 Hz while playing
 *   player://level     LevelEvent       about 30 Hz while playing
 *   player://error     PlayerErrorEvent
 *   player://queue     QueueEvent       after EVERY queue/history change (contract v2)
 *
 * Library (contract v4). Stored by the backend in `%APPDATA%\com.groove.player\library.json`
 * (atomic temp-file swap). Every mutation returns the full `Library` AND emits
 * `library://changed` with it. All lists are NEWEST FIRST. Rust uses
 * `#[tauri::command(rename_all = "snake_case")]`, so argument keys stay snake_case here.
 *   library_get       ()                                   -> Library
 *   library_set_liked ({ track: Track, liked: boolean })   -> Library   idempotent
 *   playlist_create   ({ name, tracks, kind? })            -> Library   new playlist at index 0
 *                     kind: 'user' (default) | 'queue' (saved from the play queue)   (v4)
 *   playlist_rename   ({ id: string, name: string })       -> Library
 *   playlist_delete   ({ id: string })                     -> Library
 *   playlist_add      ({ id: string, track: Track })       -> Library   appended; no duplicate ids
 *   playlist_remove   ({ id: string, track_id: string })   -> Library
 *   playlist_move     ({ id, track_id, to: number })       -> Library   reorder; `to` clamped (v4)
 *   recent_clear      ()                                   -> Library
 * Recent is recorded by the BACKEND when a new track starts playing (max 100, de-duplicated by
 * track id: a replay moves the entry to the top and adds 1 to its `play_count`). Names are
 * trimmed, 1..=80 chars; a blank name rejects. An unknown playlist id rejects with kind 'other'.
 * `open_external(url)` opens an http(s) link in the system browser (tauri-plugin-opener).
 *   library://changed  Library          after EVERY library change (incl. a recorded play)
 *
 * Home feed (contract v5). Public YouTube Music data via RustyPipe; no login. Each result is
 * cached by the backend for 30 min per argument set; on a network failure a cached (stale)
 * value is returned if one exists, otherwise the command rejects with an `IpcError`.
 *   feed_charts       ({ country?: string })  -> Track[]      top songs; default country from locale, else 'US'
 *   feed_new_releases ()                      -> FeedAlbum[]  new albums / singles
 *   feed_radio        ({ track_id: string })  -> Track[]      mix seeded by a song; max 25, seed dropped, deduped
 *   feed_album        ({ album_id: string })  -> Track[]      album tracks in order
 */

export interface Track {
  /** YouTube video id */
  id: string;
  title: string;
  /** Artists (YouTube Music) or channel name (YouTube), already joined with ", " */
  artists: string;
  duration_secs?: number | null;
  cover_url?: string | null;
  /** true for regular YouTube results, false for YouTube Music songs */
  from_youtube: boolean;
}

export type PlayerStatus = 'idle' | 'loading' | 'playing' | 'paused' | 'error';

export interface PlayerStateEvent {
  status: PlayerStatus;
  track?: Track | null;
  message?: string | null;
}

export interface PositionEvent {
  position_secs: number;
  duration_secs: number;
}

export interface LevelEvent {
  /** RMS-ish output level, 0..1 */
  level: number;
}

/** Repeat behaviour at the end of a track. */
export type RepeatMode = 'off' | 'all' | 'one';

/** `player://queue`: the upcoming queue and history after any change. history oldest-first, max 50. */
export interface QueueEvent {
  upcoming: Track[];
  history: Track[];
}

/** Full player state, returned by `get_state()` so the UI can resync after a webview reload. */
export interface PlayerSnapshot {
  status: PlayerStatus;
  track: Track | null;
  message: string | null;
  position_secs: number;
  duration_secs: number;
  upcoming: Track[];
  history: Track[];
  repeat: RepeatMode;
}

export type ErrorKind = 'bot_check' | 'network' | 'other';

export interface PlayerErrorEvent {
  kind: ErrorKind;
  message: string;
}

/** Rejection value of a failed command. */
export type IpcError = PlayerErrorEvent;

export interface LyricsPayload {
  /** LRC text with `[mm:ss.xx]` line stamps (optionally `<mm:ss.xx>` word stamps). */
  synced_lrc?: string | null;
  /** Unsynced lyrics, one line per row. */
  plain?: string | null;
  /** Shown as a credit, e.g. "LRCLIB". */
  source?: string | null;
}

/** A liked song. `added_at` is unix milliseconds. */
export interface LikedEntry {
  track: Track;
  added_at: number;
}

/** 'queue' = saved from the play queue; 'user' = made by hand. Missing means 'user'. */
export type PlaylistKind = 'user' | 'queue';

export interface Playlist {
  /** Backend-generated, opaque. */
  id: string;
  name: string;
  /** unix milliseconds */
  created_at: number;
  updated_at: number;
  /** In play order. */
  tracks: Track[];
  kind?: PlaylistKind;
}

/** A recently played song. `played_at` is unix milliseconds (latest play). */
export interface RecentEntry {
  track: Track;
  played_at: number;
  /** Plays since the entry entered Recent (missing in older data = 1). */
  play_count?: number;
}

/** The whole saved library. Every list is newest first. */
export interface Library {
  liked: LikedEntry[];
  playlists: Playlist[];
  recent: RecentEntry[];
}

/** An album card on the Home feed (`feed_new_releases`). Open it with `feedAlbum(id)`. */
export interface FeedAlbum {
  /** YouTube Music album id (browse id, e.g. "MPREb_...") */
  id: string;
  title: string;
  /** Artists already joined with ", " */
  artist: string;
  cover_url?: string | null;
  year?: number | null;
}

export const RECENT_MAX = 100;
export const PLAYLIST_NAME_MAX = 80;

export interface EventMap {
  'player://state': PlayerStateEvent;
  'player://position': PositionEvent;
  'player://level': LevelEvent;
  'player://error': PlayerErrorEvent;
  'player://queue': QueueEvent;
  'library://changed': Library;
}

export type EventName = keyof EventMap;
export type Unlisten = () => void;

export interface Backend {
  readonly kind: 'mock' | 'tauri';
  search(query: string): Promise<Track[]>;
  play(track: Track): Promise<void>;
  pause(): Promise<void>;
  resume(): Promise<void>;
  seek(secs: number): Promise<void>;
  set_volume(volume: number): Promise<void>;
  next(): Promise<void>;
  previous(): Promise<void>;
  enqueue(track: Track): Promise<void>;
  get_lyrics(track: Track): Promise<LyricsPayload | null>;
  set_queue(tracks: Track[]): Promise<void>;
  set_repeat(mode: RepeatMode): Promise<void>;
  get_state(): Promise<PlayerSnapshot>;
  library_get(): Promise<Library>;
  library_set_liked(track: Track, liked: boolean): Promise<Library>;
  playlist_create(name: string, tracks: Track[], kind?: PlaylistKind): Promise<Library>;
  playlist_rename(id: string, name: string): Promise<Library>;
  playlist_delete(id: string): Promise<Library>;
  playlist_add(id: string, track: Track): Promise<Library>;
  playlist_remove(id: string, trackId: string): Promise<Library>;
  playlist_move(id: string, trackId: string, to: number): Promise<Library>;
  recent_clear(): Promise<Library>;
  /** Opens an http(s) URL in the system browser. */
  open_external(url: string): Promise<void>;
  /** Top songs chart. `country` is an ISO 3166-1 alpha-2 code; omitted = backend default. */
  feedCharts(country?: string): Promise<Track[]>;
  /** New album / single releases. */
  feedNewReleases(): Promise<FeedAlbum[]>;
  /** A mix seeded by `trackId` (max 25, seed excluded, no duplicates). */
  feedRadio(trackId: string): Promise<Track[]>;
  /** The tracks of an album from `feedNewReleases`. */
  feedAlbum(albumId: string): Promise<Track[]>;
  listen<K extends EventName>(event: K, handler: (payload: EventMap[K]) => void): Promise<Unlisten>;
}

const BOT_CHECK_PATTERN = /sign in to confirm|not a bot|bot check/i;
const NETWORK_PATTERN = /network|timed? ?out|connection|dns|offline|unreachable/i;

/** Guesses an error kind from free text (for backends that reject with plain strings). */
export function classifyError(message: string): ErrorKind {
  if (BOT_CHECK_PATTERN.test(message)) return 'bot_check';
  if (NETWORK_PATTERN.test(message)) return 'network';
  return 'other';
}

/** Normalizes anything a command can reject with into an `IpcError`. */
export function toIpcError(error: unknown): IpcError {
  if (typeof error === 'string') return { kind: classifyError(error), message: error };
  if (error && typeof error === 'object') {
    const record = error as Record<string, unknown>;
    const message = typeof record.message === 'string' ? record.message : String(error);
    const kind = record.kind;
    if (kind === 'bot_check' || kind === 'network' || kind === 'other') return { kind, message };
    return { kind: classifyError(message), message };
  }
  return { kind: 'other', message: String(error) };
}

function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

let backendPromise: Promise<Backend> | undefined;

/**
 * Returns the active backend. `VITE_BACKEND=mock|tauri` forces one; otherwise the Tauri
 * adapter is used inside a Tauri window and the mock everywhere else (`npm run dev`).
 */
export function getBackend(): Promise<Backend> {
  if (!backendPromise) {
    const forced = import.meta.env.VITE_BACKEND as string | undefined;
    const useTauri = forced ? forced === 'tauri' : isTauri();
    backendPromise = useTauri
      ? import('./ipc.tauri').then((m) => m.createTauriBackend())
      : import('./ipc.mock').then((m) => m.createMockBackend());
  }
  return backendPromise;
}
