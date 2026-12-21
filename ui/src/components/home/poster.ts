/**
 * Pure helpers for the Home poster: the wordmark letters, a barcode drawn from a track id,
 * the palette swatch list and the poster's footer meta line. No DOM here, so it is unit-tested.
 */

/** The wordmark, one entry per letter so each can sit in its own entrance mask. */
export const WORDMARK = ['G', 'R', 'O', 'O', 'V', 'E', '/', '3', '3'] as const;

/** 33⅓ rpm is one turn every 1.8 s; the hero record spins at the real speed. */
export const RPM_SECONDS = 60 / (100 / 3);

/** FNV-1a 32-bit: a small stable hash so the same track always prints the same barcode. */
export function hash32(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h >>> 0;
}

export interface Bar {
  /** Bar width in px (1-3). */
  w: number;
  /** Gap after the bar in px (1-2). */
  gap: number;
}

/** A barcode-like strip: `count` bars whose widths come from the seed. Starts and ends on a 2px guard. */
export function barcode(seed: string, count = 30): Bar[] {
  let h = hash32(seed || 'groove33');
  const bars: Bar[] = [];
  for (let i = 0; i < count; i++) {
    // xorshift32 for the next pseudo-random value.
    h ^= h << 13;
    h >>>= 0;
    h ^= h >>> 17;
    h ^= h << 5;
    h >>>= 0;
    const guard = i === 0 || i === count - 1;
    bars.push({ w: guard ? 2 : 1 + (h % 3), gap: 1 + ((h >>> 4) % 2) });
  }
  return bars;
}

/** Digits printed under the barcode: 12 digits from the seed, grouped 1-5-5-1 like a UPC. */
export function barcodeDigits(seed: string): string {
  const n = hash32(seed || 'groove33');
  const m = hash32(`${seed}:33`);
  const digits = `${n}${m}`.padEnd(12, '3').slice(0, 12);
  return `${digits[0]} ${digits.slice(1, 6)} ${digits.slice(6, 11)} ${digits[11]}`;
}

export interface SwatchInfo {
  key: string;
  label: string;
  value: string;
}

type PaletteLike = Partial<Record<'paper' | 'ink' | 'accent' | 'accent2' | 'glow', unknown>> | null | undefined;

/** The palette as a labelled swatch column (only real colour strings make it in). */
export function swatches(p: PaletteLike): SwatchInfo[] {
  const order: [keyof NonNullable<PaletteLike>, string][] = [
    ['paper', 'Paper'],
    ['ink', 'Ink'],
    ['accent', 'Accent'],
    ['accent2', 'Tint'],
    ['glow', 'Glow'],
  ];
  const out: SwatchInfo[] = [];
  for (const [key, label] of order) {
    const v = p?.[key];
    if (typeof v === 'string' && v.trim()) out.push({ key, label, value: v.trim().toUpperCase() });
  }
  return out;
}

/** Two-digit catalogue number ("01", "12") for a 0-based row index. */
export function plate(index: number): string {
  return String(Math.max(0, Math.floor(index)) + 1).padStart(2, '0');
}
