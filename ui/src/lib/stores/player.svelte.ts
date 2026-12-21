import {
  getBackend,
  toIpcError,
  type Backend,
  type IpcError,
  type PlayerSnapshot,
  type PlayerStateEvent,
  type PlayerStatus,
  type QueueEvent,
  type RepeatMode,
  type Track,
  type Unlisten,
} from '../ipc';
import { PositionInterpolator } from '../interpolate';
import { addToQueue, cycleRepeat, moveItem, playNext, removeAt, shuffle } from '../queue-ops';
import { decodeResume, encodeResume, RESUME_KEY, resumeEnabled, resumePosition, type ResumeState } from '../resume';
import { clock } from './clock.svelte';

const VOLUME_KEY = 'groove.volume';
const REPEAT_KEY = 'groove.repeat';
const SEEK_STEP_SECS = 5;

function loadVolume(): number {
  try {
    const raw = Number(localStorage.getItem(VOLUME_KEY));
    if (Number.isFinite(raw) && raw >= 0 && raw <= 1 && localStorage.getItem(VOLUME_KEY) !== null) return raw;
  } catch {
    /* storage unavailable */
  }
  return 0.8;
}

function loadRepeat(): RepeatMode {
  try {
    const raw = localStorage.getItem(REPEAT_KEY);
    if (raw === 'off' || raw === 'all' || raw === 'one') return raw;
  } catch {
    /* storage unavailable */
  }
  return 'off';
}

/**
 * Player state mirrored from backend events. Contract v2: `player://queue` is the source of
 * truth for the queue and history. Local edits are applied optimistically for snappiness and
 * then replaced by the authoritative event payload.
 */
class PlayerStore {
  status = $state<PlayerStatus>('idle');
  track = $state<Track | null>(null);
  message = $state<string | null>(null);
  duration = $state(0);
  volume = $state(loadVolume());
  muted = $state(false);
  /** Latest output level, 0..1 (~30 Hz). */
  level = $state(0);
  queue = $state<Track[]>([]);
  history = $state<Track[]>([]);
  repeat = $state<RepeatMode>(loadRepeat());
  lastError = $state<IpcError | null>(null);
  /** True while the user drags the scrubber. */
  scrubbing = $state(false);
  /** Position under the pointer while scrubbing (seconds), else null. */
  scrubPreview = $state<number | null>(null);
  ready = $state(false);
  backendKind = $state<'mock' | 'tauri' | null>(null);

  /** Bumped whenever the interpolator changes outside the frame clock. */
  private version = $state(0);

  /** Changes on state changes and position jumps (seek, track change), not every frame. */
  get syncVersion(): number {
    return this.version;
  }
  private interp = new PositionInterpolator();
  private backend: Backend | null = null;
  private unlisten: Unlisten[] = [];
  private releaseClock: (() => void) | null = null;
  /** Restored-from-storage track waiting for play() to seek to its saved position. */
  private resumeAt: { id: string; secs: number } | null = null;
  private persistReady = false;
  private lastPersist = 0;

  isPlaying = $derived(this.status === 'playing');
  hasTrack = $derived(this.track !== null);

  private loadingFlag = $state(false);

  /**
   * True while a song is being fetched/started (from `play()` until the backend reports
   * playing/paused/idle, or an error arrives). Read-only.
   */
  get loading(): boolean {
    return this.loadingFlag;
  }

  async init(): Promise<void> {
    if (this.backend) return;
    const backend = await getBackend();
    this.backend = backend;
    this.backendKind = backend.kind;
    this.unlisten = await Promise.all([
      backend.listen('player://state', (e) => this.applyState(e)),
      backend.listen('player://position', (e) => {
        this.interp.ingest(e.position_secs, e.duration_secs, performance.now());
        if (e.duration_secs > 0) this.duration = e.duration_secs;
        if (!this.isPlaying) this.bump();
        this.persistSoon();
      }),
      backend.listen('player://level', (e) => {
        this.level = Math.max(0, Math.min(1, e.level));
      }),
      backend.listen('player://error', (e) => {
        this.lastError = e;
        this.loadingFlag = false;
      }),
      // Contract v2: the queue event is authoritative; it replaces any optimistic local edit.
      backend.listen('player://queue', (e) => this.applyQueue(e)),
    ]);
    await this.run(() => backend.set_volume(this.effectiveVolume()));
    // Push the persisted repeat mode, then resync everything from the backend snapshot. This
    // covers a webview reload: the backend may already be mid-playback with a populated queue.
    await this.run((b) => b.set_repeat(this.repeat));
    await this.run(async (b) => this.applySnapshot(await b.get_state()));
    // Fresh launch (backend has nothing loaded): bring back the last track + position, paused.
    if (!this.track) await this.restoreSession();
    this.persistReady = true;
    window.addEventListener('pagehide', this.persistNow);
    this.ready = true;
  }

  dispose(): void {
    this.persistNow();
    window.removeEventListener('pagehide', this.persistNow);
    for (const off of this.unlisten) off();
    this.unlisten = [];
    this.releaseClock?.();
    this.releaseClock = null;
  }

  /** Smoothed position in seconds. Reactive per frame while playing. */
  position(): number {
    void this.version;
    return this.interp.position(clock.now);
  }

  progress(): number {
    const d = this.duration;
    return d > 0 ? Math.min(1, this.position() / d) : 0;
  }

  /** Non-reactive position read (seconds). */
  positionNow(): number {
    return this.interp.position(performance.now());
  }

  /** Non-reactive read for animation loops. */
  progressNow(): number {
    const d = this.duration;
    return d > 0 ? Math.min(1, this.interp.position(performance.now()) / d) : 0;
  }

  // ---- commands -----------------------------------------------------------------------

  async play(track: Track): Promise<void> {
    if (this.resumeAt && this.resumeAt.id !== track.id) this.resumeAt = null;
    this.applyState({ status: 'loading', track });
    const failed = await this.run((b) => b.play(track));
    // A rejected play() must not leave the UI stuck in 'loading'.
    if (failed && this.status === 'loading' && this.track?.id === track.id) {
      this.applyState({ status: 'error', track, message: this.lastError?.message ?? null });
    }
  }

  async togglePlay(): Promise<void> {
    switch (this.status) {
      case 'playing':
        return this.pause();
      case 'paused':
        return this.resume();
      case 'loading':
        return;
      default:
        if (this.track) return this.play(this.track);
        if (this.queue.length > 0) return this.next();
    }
  }

  async pause(): Promise<void> {
    if (this.status !== 'playing') return;
    this.applyState({ status: 'paused', track: this.track });
    await this.run((b) => b.pause());
  }

  async resume(): Promise<void> {
    if (this.status !== 'paused') return;
    this.applyState({ status: 'playing', track: this.track });
    await this.run((b) => b.resume());
  }

  async seek(secs: number): Promise<void> {
    if (!this.track) return;
    const max = this.duration > 0 ? this.duration : secs;
    const target = Math.max(0, Math.min(max, secs));
    this.interp.seek(target, performance.now());
    this.bump();
    // A restored-but-not-started track has nothing loaded in the backend yet: just move the
    // resume point; play() seeks there once the song starts.
    if (this.resumeAt && this.resumeAt.id === this.track.id && this.status !== 'playing' && this.status !== 'paused') {
      this.resumeAt = { id: this.track.id, secs: target };
      this.persistNow();
      return;
    }
    await this.run((b) => b.seek(target));
  }

  seekBy(deltaSecs: number = SEEK_STEP_SECS): Promise<void> {
    return this.seek(this.interp.position(performance.now()) + deltaSecs);
  }

  beginScrub(secs: number): void {
    if (!this.track) return;
    this.scrubbing = true;
    this.scrubPreview = this.clampSecs(secs);
  }

  updateScrub(secs: number): void {
    if (this.scrubbing) this.scrubPreview = this.clampSecs(secs);
  }

  /** Ends a drag; seeks to the preview unless cancelled. */
  async endScrub(commit = true): Promise<void> {
    const target = this.scrubPreview;
    this.scrubbing = false;
    this.scrubPreview = null;
    if (commit && target !== null) await this.seek(target);
  }

  async next(): Promise<void> {
    await this.run((b) => b.next());
  }

  async previous(): Promise<void> {
    await this.run((b) => b.previous());
  }

  async enqueue(track: Track): Promise<void> {
    this.queue = addToQueue(this.queue, track); // optimistic; player://queue confirms
    await this.run((b) => b.enqueue(track));
  }

  /** Insert a track at the front of the queue so it plays next. */
  async playNext(track: Track): Promise<void> {
    const next = playNext(this.queue, track);
    this.queue = next; // optimistic
    await this.run((b) => b.set_queue(next));
  }

  /** Remove the upcoming item at `index`. */
  async removeFromQueue(index: number): Promise<void> {
    const next = removeAt(this.queue, index);
    this.queue = next; // optimistic
    await this.run((b) => b.set_queue(next));
  }

  /** Move an upcoming item (drag reorder / keyboard reorder). */
  async reorderQueue(from: number, to: number): Promise<void> {
    const next = moveItem(this.queue, from, to);
    this.queue = next; // optimistic
    await this.run((b) => b.set_queue(next));
  }

  /** Clear the whole upcoming queue (keeps the current track and history). */
  async clearQueue(): Promise<void> {
    this.queue = [];
    await this.run((b) => b.set_queue([]));
  }

  /** Shuffle only the upcoming queue (Fisher-Yates). */
  async shuffleQueue(): Promise<void> {
    const next = shuffle(this.queue);
    this.queue = next; // optimistic
    await this.run((b) => b.set_queue(next));
  }

  /** Play an upcoming item immediately, dropping the ones before it. */
  async playFromQueue(index: number): Promise<void> {
    const track = this.queue[index];
    if (!track) return;
    // Drop everything up to and including the chosen track; set_queue + play; the queue
    // event reconciles. Keeping the tail means "play this, keep what came after it".
    const tail = this.queue.slice(index + 1);
    this.queue = tail; // optimistic
    await this.run((b) => b.set_queue(tail));
    await this.play(track);
  }

  /**
   * Play a whole list (a playlist, Liked or Recent): `tracks[start]` now, the tracks after it
   * become the upcoming queue. `shuffled` shuffles that queue.
   */
  async playAll(tracks: Track[], start = 0, shuffled = false): Promise<void> {
    const first = tracks[start];
    if (!first) return;
    let rest = tracks.slice(start + 1);
    if (shuffled) rest = shuffle(rest);
    this.queue = rest; // optimistic
    await this.run((b) => b.set_queue(rest));
    await this.play(first);
  }

  async setRepeat(mode: RepeatMode): Promise<void> {
    this.repeat = mode;
    try {
      localStorage.setItem(REPEAT_KEY, mode);
    } catch {
      /* ignore */
    }
    await this.run((b) => b.set_repeat(mode));
  }

  cycleRepeat(): Promise<void> {
    return this.setRepeat(cycleRepeat(this.repeat));
  }

  async setVolume(v: number): Promise<void> {
    this.volume = Math.max(0, Math.min(1, Math.round(v * 100) / 100));
    if (this.volume > 0) this.muted = false;
    try {
      localStorage.setItem(VOLUME_KEY, String(this.volume));
    } catch {
      /* ignore */
    }
    await this.run((b) => b.set_volume(this.effectiveVolume()));
  }

  async toggleMute(): Promise<void> {
    this.muted = !this.muted;
    await this.run((b) => b.set_volume(this.effectiveVolume()));
  }

  dismissError(): void {
    this.lastError = null;
  }

  // ---- internals ----------------------------------------------------------------------

  private clampSecs(secs: number): number {
    const max = this.duration > 0 ? this.duration : Math.max(0, secs);
    return Math.max(0, Math.min(max, secs));
  }

  private effectiveVolume(): number {
    return this.muted ? 0 : this.volume;
  }

  private bump() {
    this.version++;
    clock.touch();
  }

  /** Runs a backend command; records a rejection in `lastError`. Resolves true if it failed. */
  private async run(fn: (backend: Backend) => Promise<void>): Promise<boolean> {
    const backend = this.backend ?? (await getBackend());
    try {
      await fn(backend);
      return false;
    } catch (error) {
      this.lastError = toIpcError(error);
      return true;
    }
  }

  private applyState(e: PlayerStateEvent): void {
    const now = performance.now();
    const incoming = e.track ?? null;
    const current = this.track;

    if (incoming && incoming.id !== current?.id) {
      // Queue/history are driven by player://queue now, not reconstructed here.
      this.track = incoming;
      if (this.resumeAt && this.resumeAt.id !== incoming.id) this.resumeAt = null;
      this.duration = incoming.duration_secs ?? 0;
      this.interp.reset(now, this.duration);
      this.level = 0;
      this.lastError = null;
    } else if (incoming && current) {
      // Same track, possibly with more metadata (cover, duration).
      this.track = { ...current, ...incoming };
    }

    this.status = e.status;
    this.loadingFlag = e.status === 'loading';
    this.message = e.message ?? null;
    if (e.status !== 'playing') this.level = 0;
    this.interp.setPlaying(e.status === 'playing', now);

    if (e.status === 'playing' && !this.releaseClock) {
      this.releaseClock = clock.hold();
    } else if (e.status !== 'playing' && this.releaseClock) {
      this.releaseClock();
      this.releaseClock = null;
    }
    this.bump();

    // The restored track has actually started: jump to where the user left off.
    const resume = this.resumeAt;
    if (resume && (e.status === 'playing' || e.status === 'paused') && this.track?.id === resume.id) {
      this.resumeAt = null;
      if (resume.secs > 0) void this.seek(resume.secs);
    } else if (resume && e.status === 'error') {
      this.resumeAt = null;
    }
    if (e.status !== 'playing' && e.status !== 'loading') this.persistNow();
  }

  /** Authoritative queue/history from `player://queue`; replaces any optimistic local edit. */
  private applyQueue(e: QueueEvent): void {
    this.queue = e.upcoming;
    this.history = e.history;
    this.persistNow();
  }

  // ---- resume after reopening ---------------------------------------------------------

  /** Restores the last session's track, position and queue without starting playback. */
  private async restoreSession(): Promise<void> {
    if (!resumeEnabled()) return;
    let saved: ResumeState | null = null;
    try {
      saved = decodeResume(localStorage.getItem(RESUME_KEY));
    } catch {
      /* storage unavailable */
    }
    if (!saved) return;
    const secs = resumePosition(saved.position, saved.track.duration_secs);
    const now = performance.now();
    this.track = saved.track;
    this.duration = saved.track.duration_secs ?? 0;
    this.interp.reset(now, this.duration);
    if (secs > 0) this.interp.seek(secs, now);
    this.resumeAt = { id: saved.track.id, secs };
    if (this.queue.length === 0 && saved.queue.length > 0) {
      const q = saved.queue;
      this.queue = q; // optimistic; player://queue confirms
      await this.run((b) => b.set_queue(q));
    }
    this.bump();
  }

  /** Throttled save for the ~20 Hz position stream. */
  private persistSoon(): void {
    const now = performance.now();
    if (now - this.lastPersist < 4000) return;
    this.persistNow();
  }

  /** Arrow property so it can be used directly as an event listener. */
  private persistNow = (): void => {
    if (!this.persistReady || !this.track || !resumeEnabled()) return;
    this.lastPersist = performance.now();
    const pos = this.resumeAt && this.resumeAt.id === this.track.id ? this.resumeAt.secs : this.positionNow();
    const raw = encodeResume(this.track, pos, this.queue);
    if (!raw) return;
    try {
      localStorage.setItem(RESUME_KEY, raw);
    } catch {
      /* storage full or unavailable */
    }
  };

  /** Full resync from `get_state()` (e.g. after a webview reload). */
  private applySnapshot(s: PlayerSnapshot): void {
    this.applyState({ status: s.status, track: s.track, message: s.message });
    this.queue = s.upcoming;
    this.history = s.history;
    this.repeat = s.repeat;
    if (s.duration_secs > 0) this.duration = s.duration_secs;
    this.interp.ingest(s.position_secs, s.duration_secs, performance.now());
    this.bump();
  }
}

export const player = new PlayerStore();
