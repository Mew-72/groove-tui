import { invoke } from '@tauri-apps/api/core';
import { listen as tauriListen } from '@tauri-apps/api/event';
import {
  toIpcError,
  type Backend,
  type EventMap,
  type EventName,
  type LyricsPayload,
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
    async listen<K extends EventName>(event: K, handler: (payload: EventMap[K]) => void): Promise<Unlisten> {
      return tauriListen<EventMap[K]>(event, (e) => handler(e.payload));
    },
  };
}
