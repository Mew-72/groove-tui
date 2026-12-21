import { invoke } from '@tauri-apps/api/core';
import { listen as tauriListen } from '@tauri-apps/api/event';
import {
  toIpcError,
  type Backend,
  type EventMap,
  type EventName,
  type FeedAlbum,
  type Library,
  type LyricsPayload,
  type PlayerSnapshot,
  type PlaylistKind,
  type RepeatMode,
  type Track,
  type Unlisten,
} from './ipc';

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toIpcError(error);
  }
}

/** Real backend: thin wrapper over Tauri `invoke` / `listen`. */
export function createTauriBackend(): Backend {
  return {
    kind: 'tauri',
    search: (query: string) => call<Track[]>('search', { query }),
    play: (track: Track) => call<void>('play', { track }),
    pause: () => call<void>('pause'),
    resume: () => call<void>('resume'),
    seek: (secs: number) => call<void>('seek', { secs }),
    set_volume: (volume: number) => call<void>('set_volume', { volume }),
    next: () => call<void>('next'),
    previous: () => call<void>('previous'),
    enqueue: (track: Track) => call<void>('enqueue', { track }),
    get_lyrics: (track: Track) => call<LyricsPayload | null>('get_lyrics', { track }),
    set_queue: (tracks: Track[]) => call<void>('set_queue', { tracks }),
    set_repeat: (mode: RepeatMode) => call<void>('set_repeat', { mode }),
    get_state: () => call<PlayerSnapshot>('get_state'),
    library_get: () => call<Library>('library_get'),
    library_set_liked: (track: Track, liked: boolean) => call<Library>('library_set_liked', { track, liked }),
    playlist_create: (name: string, tracks: Track[], kind: PlaylistKind = 'user') =>
      call<Library>('playlist_create', { name, tracks, kind }),
    playlist_rename: (id: string, name: string) => call<Library>('playlist_rename', { id, name }),
    playlist_delete: (id: string) => call<Library>('playlist_delete', { id }),
    playlist_add: (id: string, track: Track) => call<Library>('playlist_add', { id, track }),
    playlist_remove: (id: string, trackId: string) => call<Library>('playlist_remove', { id, track_id: trackId }),
    playlist_move: (id: string, trackId: string, to: number) =>
      call<Library>('playlist_move', { id, track_id: trackId, to }),
    recent_clear: () => call<Library>('recent_clear'),
    open_external: (url: string) => call<void>('plugin:opener|open_url', { url }),
    feedCharts: (country?: string) => call<Track[]>('feed_charts', { country: country ?? null }),
    feedNewReleases: () => call<FeedAlbum[]>('feed_new_releases'),
    feedRadio: (trackId: string) => call<Track[]>('feed_radio', { track_id: trackId }),
    feedAlbum: (albumId: string) => call<Track[]>('feed_album', { album_id: albumId }),
    async listen<K extends EventName>(event: K, handler: (payload: EventMap[K]) => void): Promise<Unlisten> {
      return tauriListen<EventMap[K]>(event, (e) => handler(e.payload));
    },
  };
}
