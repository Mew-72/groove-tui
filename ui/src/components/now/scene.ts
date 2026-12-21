/**
 * Pure helpers for the Now Playing scene: a barcode drawn from the track id, the palette as a
 * swatch list, and the live rpm tag. Copied from the old Home poster helpers so this page does
 * not depend on components/home. No DOM here, so it is unit-tested.
 */
import { PLATTER_RPM } from '../../lib/turntable-math';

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
  value: string;
}

type PaletteLike = Partial<Record<'paper' | 'ink' | 'accent' | 'accent2' | 'glow', unknown>> | null | undefined;

/** The palette as a swatch column (only real colour strings make it in). */
export function swatches(p: PaletteLike): SwatchInfo[] {
  const keys = ['paper', 'ink', 'accent', 'accent2', 'glow'] as const;
  const out: SwatchInfo[] = [];
  for (const key of keys) {
    const v = p?.[key];
    if (typeof v === 'string' && v.trim()) out.push({ key, value: v.trim().toUpperCase() });
  }
  return out;
}

/**
 * The giant title's lines: one line for a single word or a short title, otherwise two lines
 * split at the word boundary that balances their lengths best. The first line stands on the
 * turntable's top edge; the second runs behind the sleeve and the vinyl (drawn there as an
 * outline), so neither line is ever cut mid-word.
 */
export function splitTitle(text: string, oneLineMax = 12): string[] {
  const clean = text.trim().replace(/\s+/g, ' ');
  const words = clean.split(' ');
  if (words.length < 2 || clean.length <= oneLineMax) return [clean];
  let best = 1;
  let bestDiff = Number.POSITIVE_INFINITY;
  for (let i = 1; i < words.length; i++) {
    const a = words.slice(0, i).join(' ').length;
    const b = words.slice(i).join(' ').length;
    const diff = Math.abs(a - b);
    // On a tie keep the longer first line (it is the one fully on the paper).
    if (diff < bestDiff || (diff === bestDiff && a > b)) {
      best = i;
      bestDiff = diff;
    }
  }
  return [words.slice(0, best).join(' '), words.slice(best).join(' ')];
}

/** The rpm tag: what the platter is really doing (its display speed, or 0 when stopped). */
export function rpmTag(spinning: boolean): string {
  return `RPM ${String(spinning ? PLATTER_RPM : 0).padStart(2, '0')} · Sel 33⅓`;
}
