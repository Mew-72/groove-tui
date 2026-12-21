/**
 * Main window <-> mini player messages, sent over a same-origin BroadcastChannel.
 *
 * The main window stays the single source of truth (it owns the backend connection, the
 * queue mirror and the mock). The mini player is a remote view: it renders snapshots and
 * sends commands back. This works the same for a Tauri window, a Document Picture-in-Picture
 * window and a plain browser popup.
 */
import type { PlayerStatus, RepeatMode, Track } from '../ipc';
import type { Theme } from '../stores/ui.svelte';

export const MINI_CHANNEL = 'groove.mini';
export const MINI_QUERY = 'mini';

export interface MiniSnapshot {
  status: PlayerStatus;
  track: Track | null;
  message: string | null;
  durationSecs: number;
  positionSecs: number;
  /** Epoch ms (timeOrigin + now) when positionSecs was sampled; windows have different performance clocks. */
  sampledAt: number;
  queue: Track[];
  canGoBack: boolean;
  volume: number;
  muted: boolean;
  repeat: RepeatMode;
  theme: Theme;
  /** The main window's poster palette (--art-* colours); absent from older main windows. */
  palette?: MiniPalette;
  /** The main window's resolved reduced-motion setting (ui.reducedMotion). */
  reducedMotion?: boolean;
}

/** The five --art-* colours the main window paints with (see lib/palette.ts). */
export interface MiniPalette {
  paper: string;
  ink: string;
  accent: string;
  accent2: string;
  glow: string;
}

/** Inline style string setting --art-paper / --art-ink / ... from a mini palette. */
export function miniPaletteStyle(p: MiniPalette | null | undefined): string | undefined {
  if (!p) return undefined;
  return `--art-paper: ${p.paper}; --art-ink: ${p.ink}; --art-accent: ${p.accent}; --art-accent2: ${p.accent2}; --art-glow: ${p.glow}`;
}

export type MiniCommand =
  | { name: 'toggle' }
  | { name: 'next' }
  | { name: 'previous' }
  | { name: 'seek'; secs: number }
  | { name: 'volume'; value: number }
  | { name: 'mute' }
  | { name: 'repeat' }
  | { name: 'shuffle' }
  | { name: 'theme' };

/**
 * `ready`: a main window (re)started; the mini answers with `hello`.
 * `close`: the main window is going away. The mini waits briefly, because a reload sends
 * `close` and then `ready`.
 */
export type MainToMini = { type: 'snapshot'; snapshot: MiniSnapshot } | { type: 'close' } | { type: 'ready' };

/** How long the mini waits for a reloading main window before closing. */
export const CLOSE_GRACE_MS = 2500;

export type MiniToMain =
  | { type: 'hello' }
  | { type: 'command'; command: MiniCommand }
  | { type: 'expand' }
  | { type: 'bye' };

/** High-resolution wall clock shared by all windows. */
export function epochNow(): number {
  return performance.timeOrigin + performance.now();
}

/** Converts an epoch timestamp from another window into this window's performance.now() scale. */
export function toLocalTime(epochMs: number): number {
  return epochMs - performance.timeOrigin;
}

export function isMiniView(): boolean {
  return new URLSearchParams(location.search).get('view') === MINI_QUERY;
}
