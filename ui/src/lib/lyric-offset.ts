/**
 * Lyric timing offsets. Positive = the lyrics come LATER than the song's clock says (use it when
 * lines light up before the singer); negative = earlier (lines lag behind the singer).
 * One global offset (hardware, e.g. Bluetooth headphones) plus one per track (a different
 * recording than the one the lyrics were timed for).
 */
export const OFFSET_STEP_MS = 100;
export const OFFSET_MAX_MS = 5000;
export const MAX_SAVED_TRACKS = 200;

/** Whole 10 ms steps, within +/- OFFSET_MAX_MS. Anything that is not a number is 0. */
export function clampOffset(ms: number): number {
  if (!Number.isFinite(ms)) return 0;
  const stepped = Math.round(ms / 10) * 10;
  return Math.max(-OFFSET_MAX_MS, Math.min(OFFSET_MAX_MS, stepped)) || 0;
}

/** "+0.3s", "−1.2s", "0.0s". Two decimals only when the value is not a multiple of 100 ms. */
export function formatOffset(ms: number): string {
  const v = clampOffset(ms);
  const secs = Math.abs(v) / 1000;
  const text = secs.toFixed(v % 100 === 0 ? 1 : 2);
  return v > 0 ? `+${text}s` : v < 0 ? `\u2212${text}s` : `${text}s`;
}

/** The clock the lyric lines are matched against. */
export function lyricTime(positionSecs: number, leadSecs: number, offsetMs: number): number {
  return positionSecs + leadSecs - offsetMs / 1000;
}

export function parseOffsets(raw: string | null): Record<string, number> {
  if (!raw) return {};
  try {
    const data: unknown = JSON.parse(raw);
    if (!data || typeof data !== 'object' || Array.isArray(data)) return {};
    const out: Record<string, number> = {};
    for (const [id, v] of Object.entries(data as Record<string, unknown>)) {
      if (typeof v !== 'number') continue;
      const c = clampOffset(v);
      if (c !== 0) out[id] = c;
    }
    return out;
  } catch {
    return {};
  }
}

/** Keeps the newest MAX_SAVED_TRACKS entries (object insertion order) and drops zeros. */
export function encodeOffsets(map: Record<string, number>): string {
  const entries = Object.entries(map).filter(([, v]) => v !== 0);
  return JSON.stringify(Object.fromEntries(entries.slice(-MAX_SAVED_TRACKS)));
}
