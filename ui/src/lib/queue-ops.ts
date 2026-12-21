/**
 * Pure, side-effect-free helpers for upcoming-queue editing. The player store calls these
 * then pushes the result to the backend with `set_queue`, so the logic stays testable
 * without a backend or Svelte runtime.
 *
 * Every function returns a NEW array; the input is never mutated.
 */
import type { Track } from './ipc';

/** Removes the item at `index` (out-of-range indices are returned unchanged). */
export function removeAt<T>(items: readonly T[], index: number): T[] {
  if (index < 0 || index >= items.length) return [...items];
  return items.filter((_, i) => i !== index);
}

/**
 * Moves the item at `from` to `to`, shifting the rest. Indices are clamped into range so a
 * drag that overshoots the ends still lands at the first/last slot.
 */
export function moveItem<T>(items: readonly T[], from: number, to: number): T[] {
  const n = items.length;
  if (n === 0) return [];
  const f = clamp(from, 0, n - 1);
  const t = clamp(to, 0, n - 1);
  if (f === t) return [...items];
  const next = [...items];
  const [moved] = next.splice(f, 1);
  next.splice(t, 0, moved!);
  return next;
}

/** A deterministic 0..1 PRNG (mulberry32) so shuffle is reproducible in tests. */
export function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Fisher-Yates shuffle. `rng` returns a value in [0, 1); it defaults to Math.random but a
 * seeded PRNG can be injected for deterministic tests. Returns a new array.
 */
export function shuffle<T>(items: readonly T[], rng: () => number = Math.random): T[] {
  const out = [...items];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(rng() * (i + 1));
    [out[i], out[j]] = [out[j]!, out[i]!];
  }
  return out;
}

/**
 * Inserts `track` at the FRONT of the upcoming queue (used by "Play next"), i.e. right after
 * the current song; the rest of the queue is kept. If the track is already queued, its first
 * copy is moved to the front instead of being duplicated. Returns a new array.
 */
export function playNext(items: readonly Track[], track: Track): Track[] {
  const at = items.findIndex((x) => x.id === track.id);
  if (at === -1) return [track, ...items];
  return [track, ...items.filter((_, i) => i !== at)];
}

/**
 * Stable keys for queue rows. Duplicates of the same track get `id#1`, `id#2`... so keys do
 * not depend on position and reorder animations track the moved row.
 */
export function queueKeys(items: readonly Pick<Track, 'id'>[]): string[] {
  const seen = new Map<string, number>();
  return items.map((x) => {
    const n = seen.get(x.id) ?? 0;
    seen.set(x.id, n + 1);
    return `${x.id}#${n}`;
  });
}

/**
 * Drop target for a vertical drag: the index of the row under `y`, clamped so a pointer
 * above the list maps to 0 and one below it maps to the last row. `rows` are in list order.
 * Returns -1 for an empty list.
 */
export function dropIndexAt(rows: ReadonlyArray<{ top: number; bottom: number }>, y: number): number {
  const n = rows.length;
  if (n === 0) return -1;
  if (y < rows[0]!.top) return 0;
  for (let i = 0; i < n; i++) {
    const r = rows[i]!;
    // Use the gap below a row too, so the target never flickers between rows.
    const nextTop = rows[i + 1]?.top ?? Number.POSITIVE_INFINITY;
    if (y >= r.top && y < Math.max(r.bottom, nextTop)) return i;
  }
  return n - 1;
}

/** Total length of the queue in seconds (unknown durations count as 0). */
export function queueDuration(items: readonly Pick<Track, 'duration_secs'>[]): number {
  return items.reduce((sum, x) => sum + (x.duration_secs && x.duration_secs > 0 ? x.duration_secs : 0), 0);
}

/** Appends `track` (used by "Add to queue"). Returns a new array. */
export function addToQueue(items: readonly Track[], track: Track): Track[] {
  return [...items, track];
}

/** The next repeat mode in the off -> all -> one -> off cycle. */
export function cycleRepeat(mode: 'off' | 'all' | 'one'): 'off' | 'all' | 'one' {
  return mode === 'off' ? 'all' : mode === 'all' ? 'one' : 'off';
}

function clamp(n: number, lo: number, hi: number): number {
  return n < lo ? lo : n > hi ? hi : n;
}
