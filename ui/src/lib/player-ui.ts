/**
 * Small pure helpers shared by the Now Playing page, the turntable and the mini player, so
 * the two players present state (empty, loading, repeat, marquee timing) the same way.
 */
import type { PlayerStatus, RepeatMode } from './ipc';
import type { TonearmMode } from './turntable-math';

/** The one empty state. Use these strings everywhere nothing is loaded. */
export const EMPTY_TITLE = 'Nothing playing yet';
export const EMPTY_HINT = 'Search for a song to drop the needle.';
export const EMPTY_HINT_MINI = 'Search for a song in the main window.';
export const LOADING_NOTE = 'Finding the stream…';

/** Source label shown beside the track (YouTube video vs YouTube Music song). */
export function sourceLabel(fromYoutube: boolean): string {
  return fromYoutube ? 'YouTube' : 'YouTube Music';
}

export interface TurntableVisual {
  /** Platter motor on. */
  spinning: boolean;
  armMode: TonearmMode;
  /** Label artwork dimmed / desaturated (paused with a track). */
  dimmed: boolean;
}

/**
 * Turntable state for a player status:
 *  - nothing loaded / ended (idle) / error: still platter, arm on its rest
 *  - loading: still platter, arm cued (lifted) over the record
 *  - playing: platter spins, arm on the groove (lifted while scrubbing)
 *  - paused: platter coasts to a stop, arm stays cued over the record, artwork dims
 */
export function turntableVisual(status: PlayerStatus, hasTrack: boolean, scrubbing = false): TurntableVisual {
  if (!hasTrack) return { spinning: false, armMode: 'rest', dimmed: false };
  switch (status) {
    case 'playing':
      return { spinning: true, armMode: scrubbing ? 'cue' : 'play', dimmed: false };
    case 'paused':
      return { spinning: false, armMode: 'cue', dimmed: true };
    case 'loading':
      return { spinning: false, armMode: 'cue', dimmed: false };
    default:
      return { spinning: false, armMode: 'rest', dimmed: false };
  }
}

export interface RepeatInfo {
  on: boolean;
  icon: 'repeat' | 'repeatOne';
  /** Spoken / tooltip label. */
  label: string;
  /** Short text for the toggle flash. */
  short: string;
}

export function repeatInfo(mode: RepeatMode): RepeatInfo {
  switch (mode) {
    case 'one':
      return { on: true, icon: 'repeatOne', label: 'Repeat: this track', short: 'Repeat one' };
    case 'all':
      return { on: true, icon: 'repeat', label: 'Repeat: whole queue', short: 'Repeat all' };
    default:
      return { on: false, icon: 'repeat', label: 'Repeat: off', short: 'Repeat off' };
  }
}

/** Marquee scroll ceiling in px/s: slow enough to read while it moves. */
export const MARQUEE_MAX_SPEED = 24;
/** Share of each cycle the text holds still at its start position. */
export const MARQUEE_HOLD = 0.22;

export interface MarqueeTiming {
  run: boolean;
  /** Distance of one loop (text + gap), px. */
  distance: number;
  /** Seconds per cycle, including the hold. */
  duration: number;
}

export function marqueeTiming(textWidth: number, boxWidth: number, speed: number, gap: number, reducedMotion = false): MarqueeTiming {
  const run = !reducedMotion && boxWidth > 0 && textWidth > boxWidth + 1;
  const distance = textWidth + gap;
  const v = Math.max(4, Math.min(MARQUEE_MAX_SPEED, Number.isFinite(speed) ? speed : MARQUEE_MAX_SPEED));
  return { run, distance, duration: distance / v / (1 - MARQUEE_HOLD) };
}
