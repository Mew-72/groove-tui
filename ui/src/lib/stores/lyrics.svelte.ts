import { getBackend, toIpcError, type IpcError, type Track } from '../ipc';
import { toLyrics, type Lyrics } from '../lyrics';

const PANEL_KEY = 'groove.lyrics';

export type LyricsStatus = 'idle' | 'loading' | 'ready' | 'none' | 'error';

/** Lyrics for the current track, fetched lazily and cached per track id. */
class LyricsStore {
  /** Lyrics panel shown on Now Playing. */
  open = $state(loadOpen());
  status = $state<LyricsStatus>('idle');
  lyrics = $state.raw<Lyrics | null>(null);
  error = $state<IpcError | null>(null);
  trackId = $state<string | null>(null);

  private cache = new Map<string, Lyrics | null>();
  private requestId = 0;

  toggle(): void {
    this.open = !this.open;
    try {
      localStorage.setItem(PANEL_KEY, this.open ? '1' : '0');
    } catch {
      /* ignore */
    }
  }

  /** Load lyrics for `track` (no-op if already loaded). */
  async load(track: Track | null): Promise<void> {
    if (!track) {
      this.requestId++;
      this.trackId = null;
      this.lyrics = null;
      this.status = 'idle';
      return;
    }
    if (track.id === this.trackId && this.status !== 'error') return;
    this.trackId = track.id;
    this.error = null;
    if (this.cache.has(track.id)) {
      this.lyrics = this.cache.get(track.id) ?? null;
      this.status = this.lyrics ? 'ready' : 'none';
      return;
    }
    const id = ++this.requestId;
    this.status = 'loading';
    this.lyrics = null;
    try {
      const backend = await getBackend();
      const payload = await backend.get_lyrics(track);
      if (id !== this.requestId) return;
      const lyrics = toLyrics(payload);
      this.cache.set(track.id, lyrics);
      this.lyrics = lyrics;
      this.status = lyrics ? 'ready' : 'none';
    } catch (error) {
      if (id !== this.requestId) return;
      this.error = toIpcError(error);
      this.status = 'error';
    }
  }

  retry(track: Track | null): Promise<void> {
    if (track) this.cache.delete(track.id);
    this.trackId = null;
    return this.load(track);
  }
}

function loadOpen(): boolean {
  try {
    return localStorage.getItem(PANEL_KEY) !== '0';
  } catch {
    return true;
  }
}

export const lyricsStore = new LyricsStore();
