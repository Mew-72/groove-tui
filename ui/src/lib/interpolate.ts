/**
 * Smooth playback position between `player://position` events.
 *
 * Events arrive at ~20 Hz with jitter. Between them we extrapolate at 1x speed. When a new
 * sample disagrees slightly with our estimate, the difference fades out over `smoothingMs`
 * instead of jumping, and the output never runs backwards while playing. Large differences
 * (seeks, track changes) snap immediately. After a local seek, stale samples from before the
 * seek are ignored for a short time.
 *
 * All times are milliseconds from `performance.now()`; positions are seconds.
 */
export interface InterpolatorOptions {
  /** Errors larger than this snap instead of being smoothed. */
  snapThresholdSecs: number;
  /** Time constant of the smoothing fade. */
  smoothingMs: number;
  /** Stop extrapolating this long after the last sample (stalls, buffering). */
  maxExtrapolationSecs: number;
  /** How long to ignore samples far from a local seek target. */
  seekGuardMs: number;
  /** Samples within this distance of the seek target end the guard. */
  seekToleranceSecs: number;
}

export const DEFAULT_INTERPOLATOR_OPTIONS: InterpolatorOptions = {
  snapThresholdSecs: 0.75,
  smoothingMs: 180,
  maxExtrapolationSecs: 1.5,
  seekGuardMs: 1200,
  seekToleranceSecs: 1,
};

export class PositionInterpolator {
  private readonly opts: InterpolatorOptions;
  private base = 0;
  private baseAt = 0;
  private duration = 0;
  private playing = false;
  private correction = 0;
  private correctionAt = 0;
  private lastOut = 0;
  private seekTarget: number | null = null;
  private seekAt = 0;

  constructor(options: Partial<InterpolatorOptions> = {}) {
    this.opts = { ...DEFAULT_INTERPOLATOR_OPTIONS, ...options };
  }

  get isPlaying(): boolean {
    return this.playing;
  }

  get durationSecs(): number {
    return this.duration;
  }

  /** Start over for a new track. */
  reset(now: number, durationSecs = 0): void {
    this.base = 0;
    this.baseAt = now;
    this.duration = Math.max(0, durationSecs);
    this.correction = 0;
    this.lastOut = 0;
    this.seekTarget = null;
  }

  setDuration(durationSecs: number): void {
    if (durationSecs > 0) this.duration = durationSecs;
  }

  /** Playing <-> not playing. Freezes or unfreezes at the current estimate. */
  setPlaying(playing: boolean, now: number): void {
    if (playing === this.playing) return;
    const current = this.position(now);
    this.base = current;
    this.baseAt = now;
    this.correction = 0;
    this.lastOut = current;
    this.playing = playing;
  }

  /** A local seek: jump now and ignore stale samples for a moment. */
  seek(secs: number, now: number): void {
    const target = this.clamp(secs);
    this.base = target;
    this.baseAt = now;
    this.correction = 0;
    this.lastOut = target;
    this.seekTarget = target;
    this.seekAt = now;
  }

  /** Feed a `player://position` sample. Returns false if it was ignored. */
  ingest(positionSecs: number, durationSecs: number, now: number): boolean {
    this.setDuration(durationSecs);
    const sample = this.clamp(positionSecs);

    if (this.seekTarget !== null) {
      const withinGuard = now - this.seekAt < this.opts.seekGuardMs;
      const matches = Math.abs(sample - this.seekTarget) <= this.opts.seekToleranceSecs;
      if (withinGuard && !matches) return false;
      this.seekTarget = null;
    }

    const predicted = this.position(now);
    const error = sample - predicted;

    this.base = sample;
    this.baseAt = now;

    if (!this.playing || Math.abs(error) > this.opts.snapThresholdSecs) {
      this.correction = 0;
      this.lastOut = sample;
    } else {
      // Keep the output continuous: start from the prediction and fade towards the sample.
      this.correction = predicted - sample;
      this.correctionAt = now;
    }
    return true;
  }

  /** Estimated position at `now`. */
  position(now: number): number {
    let raw = this.base;
    if (this.playing) {
      const elapsed = Math.max(0, (now - this.baseAt) / 1000);
      raw += Math.min(elapsed, this.opts.maxExtrapolationSecs);
    }
    let out = raw;
    if (this.correction !== 0) {
      const fade = Math.exp(-(now - this.correctionAt) / this.opts.smoothingMs);
      out += this.correction * fade;
      if (fade < 0.001) this.correction = 0;
    }
    out = this.clamp(out);
    if (this.playing) {
      out = Math.max(out, this.lastOut);
      this.lastOut = out;
    }
    return out;
  }

  private clamp(secs: number): number {
    const upper = this.duration > 0 ? this.duration : Number.POSITIVE_INFINITY;
    if (!Number.isFinite(secs)) return 0;
    return Math.min(upper, Math.max(0, secs));
  }
}
