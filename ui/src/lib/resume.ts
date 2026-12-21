/**
 * Pure helpers for "resume where you left off": the player store saves the current track,
 * its position and the upcoming queue to localStorage, and on a fresh launch (backend idle)
 * restores them WITHOUT auto-playing. Pressing play starts the track and seeks to the spot.
 */
import type { Track } from './ipc';

export const RESUME_KEY = 'groove.resume';
/** '0' = do not save or restore the session (Settings > Playback). Missing = on. */
export const RESUME_PREF_KEY = 'groove.resumeOnLaunch';

/** Whether "remember last song and position" is on. Defaults to on. */
export function resumeEnabled(): boolean {
  try {
    return localStorage.getItem(RESUME_PREF_KEY) !== '0';
  } catch {
    return true;
  }
}

/** Persist the pref; turning it off also forgets the saved session. */
export function setResumeEnabled(on: boolean): void {
  try {
    if (on) {
      localStorage.removeItem(RESUME_PREF_KEY);
    } else {
      localStorage.setItem(RESUME_PREF_KEY, '0');
      localStorage.removeItem(RESUME_KEY);
    }
  } catch {
    /* storage unavailable */
  }
}
/** Cap on stored upcoming tracks, to keep the storage entry small. */
export const RESUME_QUEUE_MAX = 200;
/** Positions this close to the start are not worth resuming. */
export const RESUME_MIN_SECS = 3;
/** Positions this close to the end restart the song instead. */
export const RESUME_TAIL_SECS = 5;

export interface ResumeState {
  v: 1;
  track: Track;
  /** Seconds into `track`. */
  position: number;
  queue: Track[];
  /** unix ms */
  savedAt: number;
}

function isTrack(x: unknown): x is Track {
  if (!x || typeof x !== 'object') return false;
  const t = x as Record<string, unknown>;
  return typeof t.id === 'string' && t.id !== '' && typeof t.title === 'string' && typeof t.artists === 'string';
}

function normTrack(t: Track): Track {
  return {
    id: t.id,
    title: t.title,
    artists: t.artists,
    duration_secs: typeof t.duration_secs === 'number' && Number.isFinite(t.duration_secs) ? t.duration_secs : null,
    cover_url: typeof t.cover_url === 'string' ? t.cover_url : null,
    from_youtube: t.from_youtube === true,
  };
}

/**
 * Where to resume a track saved at `position` (seconds). Returns 0 for the very start or the
 * very end (a finished song restarts), else the position clamped into the track.
 */
export function resumePosition(position: number, durationSecs: number | null | undefined): number {
  if (!Number.isFinite(position) || position < RESUME_MIN_SECS) return 0;
  const d = durationSecs && durationSecs > 0 ? durationSecs : 0;
  if (d > 0 && position >= d - RESUME_TAIL_SECS) return 0;
  return d > 0 ? Math.min(position, d) : position;
}

/** Serialize the resume state, or null when there is nothing to save. */
export function encodeResume(
  track: Track | null,
  position: number,
  queue: readonly Track[],
  savedAt: number = Date.now(),
): string | null {
  if (!track || !isTrack(track)) return null;
  const state: ResumeState = {
    v: 1,
    track: normTrack(track),
    position: Number.isFinite(position) && position > 0 ? Math.round(position * 10) / 10 : 0,
    queue: queue.filter(isTrack).slice(0, RESUME_QUEUE_MAX).map(normTrack),
    savedAt,
  };
  return JSON.stringify(state);
}

/** Parse and validate a stored resume entry. Anything malformed yields null. */
export function decodeResume(raw: string | null | undefined): ResumeState | null {
  if (!raw) return null;
  let data: unknown;
  try {
    data = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!data || typeof data !== 'object') return null;
  const d = data as Record<string, unknown>;
  if (d.v !== 1 || !isTrack(d.track)) return null;
  const position = typeof d.position === 'number' && Number.isFinite(d.position) && d.position > 0 ? d.position : 0;
  const queue = Array.isArray(d.queue) ? d.queue.filter(isTrack).slice(0, RESUME_QUEUE_MAX).map(normTrack) : [];
  const savedAt = typeof d.savedAt === 'number' ? d.savedAt : 0;
  return { v: 1, track: normTrack(d.track), position, queue, savedAt };
}
