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

export interface EventMap {
  'player://state': PlayerStateEvent;
  'player://position': PositionEvent;
  'player://level': LevelEvent;
  'player://error': PlayerErrorEvent;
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
