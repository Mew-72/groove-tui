import { getBackend, toIpcError, type IpcError, type Track } from '../ipc';
import { toLyrics, type Lyrics } from '../lyrics';
import { clampOffset, encodeOffsets, OFFSET_STEP_MS, parseOffsets } from '../lyric-offset';

const PANEL_KEY = 'groove.lyrics';
const GLOBAL_OFFSET_KEY = 'groove.lyricsOffset';
const TRACK_OFFSETS_KEY = 'groove.lyricsOffsets';

function readKey(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function writeKey(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* ignore */
  }
}

export type LyricsStatus = 'idle' | 'loading' | 'ready' | 'none' | 'error';

/** Lyrics for the current track, fetched lazily and cached per track id. */
class LyricsStore {
  /** Lyrics panel shown on Now Playing. */
  open = $state(loadOpen());
  status = $state<LyricsStatus>('idle');
  lyrics = $state.raw<Lyrics | null>(null);
  error = $state<IpcError | null>(null);
  trackId = $state<string | null>(null);

  /** Hardware delay (e.g. Bluetooth) applied to every song, ms. Positive = lyrics later. */
  globalOffsetMs = $state(clampOffset(Number(readKey(GLOBAL_OFFSET_KEY) ?? 0)));
  /** Per-song correction for a recording that differs from the one the lyrics were timed to. */
  private trackOffsets = $state<Record<string, number>>(parseOffsets(readKey(TRACK_OFFSETS_KEY)));

  /** What the lyric clock subtracts: global plus this song's own offset. */
  get effectiveOffsetMs(): number {
    return this.globalOffsetMs + this.trackOffsetMs;
  }
  /** This song's own offset, ms. */
  get trackOffsetMs(): number {
    return this.trackId ? (this.trackOffsets[this.trackId] ?? 0) : 0;
  }

  setGlobalOffset(ms: number): void {
    this.globalOffsetMs = clampOffset(ms);
    writeKey(GLOBAL_OFFSET_KEY, String(this.globalOffsetMs));
  }

  /** Nudge the current song's lyrics; `steps` of 100 ms (negative = earlier). */
  nudgeTrack(steps: number): void {
    this.setTrackOffset(this.trackOffsetMs + steps * OFFSET_STEP_MS);
  }

  setTrackOffset(ms: number): void {
    const id = this.trackId;
    if (!id) return;
    const next = { ...this.trackOffsets };
    delete next[id]; // re-insert last so the newest edits survive the size cap
    const v = clampOffset(ms);
    if (v !== 0) next[id] = v;
    this.trackOffsets = next;
    writeKey(TRACK_OFFSETS_KEY, encodeOffsets(next));
  }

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
