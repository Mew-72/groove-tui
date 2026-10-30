import {
  getBackend,
  toIpcError,
  type Backend,
  type IpcError,
  type PlayerStateEvent,
  type PlayerStatus,
  type Track,
  type Unlisten,
} from '../ipc';
import { PositionInterpolator } from '../interpolate';
import { clock } from './clock.svelte';

const VOLUME_KEY = 'groove.volume';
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

/**
 * Player state mirrored from backend events, plus the queue and history which the UI
 * reconstructs from track changes (the contract has no queue event).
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

  isPlaying = $derived(this.status === 'playing');
  hasTrack = $derived(this.track !== null);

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
      }),
      backend.listen('player://level', (e) => {
        this.level = Math.max(0, Math.min(1, e.level));
      }),
      backend.listen('player://error', (e) => {
        this.lastError = e;
      }),
    ]);
    await this.run(() => backend.set_volume(this.effectiveVolume()));
    this.ready = true;
  }

  dispose(): void {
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
    this.applyState({ status: 'loading', track });
    await this.run((b) => b.play(track));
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
    this.queue = [...this.queue, track];
    await this.run((b) => b.enqueue(track));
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

  private async run(fn: (backend: Backend) => Promise<void>): Promise<void> {
    const backend = this.backend ?? (await getBackend());
    try {
      await fn(backend);
    } catch (error) {
      this.lastError = toIpcError(error);
    }
  }

  private applyState(e: PlayerStateEvent): void {
    const now = performance.now();
    const incoming = e.track ?? null;
    const current = this.track;

    if (incoming && incoming.id !== current?.id) {
      this.reconcileQueue(current, incoming);
      this.track = incoming;
      this.duration = incoming.duration_secs ?? 0;
      this.interp.reset(now, this.duration);
      this.level = 0;
      this.lastError = null;
    } else if (incoming && current) {
      // Same track, possibly with more metadata (cover, duration).
      this.track = { ...current, ...incoming };
    }

    this.status = e.status;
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
  }

  /** Keep the mirrored queue/history in line with how the backend moved between tracks. */
  private reconcileQueue(current: Track | null, incoming: Track): void {
    const lastPlayed = this.history[this.history.length - 1];
    if (lastPlayed && lastPlayed.id === incoming.id) {
      // previous(): history top becomes current, current goes back to the queue front.
      this.history = this.history.slice(0, -1);
      if (current) this.queue = [current, ...this.queue];
      return;
    }
    const queued = this.queue.findIndex((t) => t.id === incoming.id);
    if (queued === 0) {
      this.queue = this.queue.slice(1);
    } else if (queued > 0) {
      this.queue = this.queue.filter((_, i) => i !== queued);
    }
    if (current) this.history = [...this.history, current].slice(-50);
  }
}

export const player = new PlayerStore();
