/**
 * Cover-art palette: turns the current song's artwork into a small poster palette
 * (paper, ink, two accents, a glow). Everything except `extractPalette` is pure and
 * unit-tested; `extractPalette` is the only DOM touch (Image + a 32px canvas).
 */
import { coverAt } from './cover';

export interface Palette {
  paper: string;
  ink: string;
  accent: string;
  accent2: string;
  glow: string;
  isDark: boolean;
}

export type PaletteTheme = 'dark' | 'light';
export type RGB = [number, number, number];
export interface Swatch {
  rgb: RGB;
  /** Share of the counted pixels in this bucket, 0..1. */
  weight: number;
}

/** Cream paper. Light-theme base and the fallback when art can't be read. */
export const CREAM: RGB = [243, 236, 223];
/** Near-black with a cool cast. Dark-theme base. */
export const NIGHT: RGB = [14, 13, 17];
const DEFAULT_ACCENT: RGB = [59, 31, 110];
const DEFAULT_ACCENT2: RGB = [196, 160, 232];

/** Minimum ink/paper contrast (WCAG AA body text). */
export const MIN_TEXT_CONTRAST = 4.5;

// ---------- colour maths ----------

const clamp255 = (v: number) => Math.max(0, Math.min(255, Math.round(v)));

export function rgbToHex([r, g, b]: RGB): string {
  return '#' + [r, g, b].map((v) => clamp255(v).toString(16).padStart(2, '0')).join('');
}

export function hexToRgb(hex: string): RGB {
  let h = hex.replace('#', '').trim();
  if (h.length === 3) h = h.replace(/./g, (c) => c + c);
  const n = parseInt(h.slice(0, 6), 16);
  if (!Number.isFinite(n)) return [0, 0, 0];
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** Linear blend: t=0 gives `a`, t=1 gives `b`. */
export function mix(a: RGB, b: RGB, t: number): RGB {
  return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t].map(clamp255) as RGB;
}

/** WCAG relative luminance, 0..1. */
export function luminance([r, g, b]: RGB): number {
  const lin = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

/** WCAG contrast ratio between two colours, 1..21. */
export function contrast(a: RGB, b: RGB): number {
  const la = luminance(a);
  const lb = luminance(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

/** HSL with h in degrees 0..360, s and l in 0..1. */
export function rgbToHsl([r, g, b]: RGB): [number, number, number] {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
  else if (max === gn) h = (bn - rn) / d + 2;
  else h = (rn - gn) / d + 4;
  return [h * 60, s, l];
}

export function hslToRgb(h: number, s: number, l: number): RGB {
  const hh = (((h % 360) + 360) % 360) / 360;
  if (s === 0) return [clamp255(l * 255), clamp255(l * 255), clamp255(l * 255)];
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p = 2 * l - q;
  const ch = (t: number) => {
    let x = t;
    if (x < 0) x += 1;
    if (x > 1) x -= 1;
    if (x < 1 / 6) return p + (q - p) * 6 * x;
    if (x < 1 / 2) return q;
    if (x < 2 / 3) return p + (q - p) * (2 / 3 - x) * 6;
    return p;
  };
  return [clamp255(ch(hh + 1 / 3) * 255), clamp255(ch(hh) * 255), clamp255(ch(hh - 1 / 3) * 255)];
}

function hueDistance(a: number, b: number): number {
  const d = Math.abs(a - b) % 360;
  return d > 180 ? 360 - d : d;
}

/**
 * Pushes `fg` toward black or white (whichever separates it from `bg` more) until the
 * contrast ratio reaches `min`. Returns `fg` untouched when it already passes.
 */
export function ensureContrast(fg: RGB, bg: RGB, min = MIN_TEXT_CONTRAST): RGB {
  if (contrast(fg, bg) >= min) return fg;
  const target: RGB = contrast([0, 0, 0], bg) >= contrast([255, 255, 255], bg) ? [0, 0, 0] : [255, 255, 255];
  for (let t = 0.05; t <= 1.0001; t += 0.05) {
    const c = mix(fg, target, t);
    if (contrast(c, bg) >= min) return c;
  }
  return target;
}

/**
 * Like `ensureContrast` but keeps hue and saturation: steps HSL lightness away from `bg`.
 * Used for accents so a lifted purple stays purple instead of greying out.
 */
export function ensureContrastHue(fg: RGB, bg: RGB, min: number): RGB {
  if (contrast(fg, bg) >= min) return fg;
  const [h, s, l] = rgbToHsl(fg);
  const up = luminance(bg) < 0.18;
  for (let i = 1; i <= 20; i++) {
    const nl = up ? l + ((1 - l) * i) / 20 : l - (l * i) / 20;
    const c = hslToRgb(h, s, nl);
    if (contrast(c, bg) >= min) return c;
  }
  return ensureContrast(fg, bg, min);
}

// ---------- quantise + pick ----------

/**
 * Buckets RGBA pixels into a 4-bit-per-channel grid (4096 cells) and returns the averaged
 * bucket colours, most common first. Pixels with alpha < 128 are ignored.
 */
export function quantise(data: ArrayLike<number>, maxSwatches = 12): Swatch[] {
  const sums = new Map<number, [number, number, number, number]>();
  let total = 0;
  for (let i = 0; i + 3 < data.length; i += 4) {
    if (data[i + 3]! < 128) continue;
    const r = data[i]!;
    const g = data[i + 1]!;
    const b = data[i + 2]!;
    const key = ((r >> 4) << 8) | ((g >> 4) << 4) | (b >> 4);
    const s = sums.get(key);
    if (s) {
      s[0] += r;
      s[1] += g;
      s[2] += b;
      s[3] += 1;
    } else sums.set(key, [r, g, b, 1]);
    total++;
  }
  if (total === 0) return [];
  return [...sums.values()]
    .sort((a, b) => b[3] - a[3])
    .slice(0, maxSwatches)
    .map(([r, g, b, n]) => ({ rgb: [clamp255(r / n), clamp255(g / n), clamp255(b / n)] as RGB, weight: n / total }));
}

/**
 * Picks the poster accents from quantised swatches.
 *  - accent: the most "poster-worthy" colour: saturated, mid-lightness, weighted by coverage.
 *  - accent2: the swatch that differs most from accent (hue first, then lightness).
 * Greyscale art keeps a neutral accent (its most contrasting tone) rather than inventing hue.
 */
export function pickAccent(swatches: Swatch[]): { accent: RGB; accent2: RGB; dominant: RGB } {
  if (swatches.length === 0) return { accent: DEFAULT_ACCENT, accent2: DEFAULT_ACCENT2, dominant: CREAM };
  const dominant = swatches[0]!.rgb;
  const score = (s: Swatch) => {
    const [, sat, l] = rgbToHsl(s.rgb);
    const lightPenalty = l < 0.12 || l > 0.92 ? 0.25 : 1 - Math.abs(l - 0.5) * 0.8;
    return sat * lightPenalty * (0.35 + 0.65 * Math.sqrt(s.weight));
  };
  const ranked = [...swatches].sort((a, b) => score(b) - score(a));
  let accent = ranked[0]!.rgb;
  const [ah, as] = rgbToHsl(accent);
  if (as < 0.12) {
    // Monochrome art: pick the tone farthest in luminance from the dominant one.
    const ld = luminance(dominant);
    accent = [...swatches].sort((a, b) => Math.abs(luminance(b.rgb) - ld) - Math.abs(luminance(a.rgb) - ld))[0]!.rgb;
  }
  let best: Swatch | null = null;
  let bestScore = -1;
  for (const s of swatches) {
    if (s.rgb === accent) continue;
    const [h, sat, l] = rgbToHsl(s.rgb);
    const hueTerm = as >= 0.12 && sat >= 0.12 ? hueDistance(h, ah) / 180 : 0;
    const lumTerm = Math.abs(l - rgbToHsl(accent)[2]);
    const sc = (hueTerm * 0.7 + lumTerm * 0.3) * (0.5 + 0.5 * Math.sqrt(s.weight));
    if (sc > bestScore) {
      bestScore = sc;
      best = s;
    }
  }
  let accent2: RGB;
  if (best && bestScore > 0.12) accent2 = best.rgb;
  else {
    const [h, s, l] = rgbToHsl(accent);
    accent2 = hslToRgb(h + 40, Math.min(1, s * 0.8), l > 0.5 ? l - 0.25 : l + 0.3);
  }
  return { accent, accent2, dominant };
}

// ---------- palette ----------

/**
 * Builds a themed palette around two accents.
 *  - light: cream paper lightly tinted by the accent, deep ink.
 *  - dark: very dark paper tinted by the accent, cream ink.
 * Ink always meets 4.5:1 on paper; accent is nudged to at least 3:1 so it reads as a block/line.
 */
export function buildPalette(accentIn: RGB, accent2In: RGB, theme: PaletteTheme): Palette {
  const isDark = theme === 'dark';
  const paper = isDark ? mix(NIGHT, accentIn, 0.14) : mix(CREAM, accentIn, 0.035);
  const inkBase = isDark ? mix(CREAM, accentIn, 0.08) : mix([22, 18, 26], accentIn, 0.22);
  const ink = ensureContrast(inkBase, paper, MIN_TEXT_CONTRAST);
  const accent = ensureContrastHue(accentIn, paper, 3);
  const accent2 = ensureContrastHue(accent2In, paper, 1.6);
  const [h, s, l] = rgbToHsl(accentIn);
  const g = hslToRgb(h, Math.min(1, s * 1.15 + 0.1), Math.max(0.45, Math.min(0.7, l)));
  const glow = `rgba(${g[0]}, ${g[1]}, ${g[2]}, ${isDark ? 0.55 : 0.4})`;
  return { paper: rgbToHex(paper), ink: rgbToHex(ink), accent: rgbToHex(accent), accent2: rgbToHex(accent2), glow, isDark };
}

/** Palette for already-quantised swatches. */
export function paletteFromSwatches(swatches: Swatch[], theme: PaletteTheme): Palette {
  if (swatches.length === 0) return defaultPalette(theme);
  const { accent, accent2 } = pickAccent(swatches);
  return buildPalette(accent, accent2, theme);
}

/** The house palette (deep purple on cream / on night) for a theme. */
export function defaultPalette(theme: PaletteTheme): Palette {
  return buildPalette(DEFAULT_ACCENT, DEFAULT_ACCENT2, theme);
}

/** Deep purple accent on cream paper. */
export const DEFAULT_PALETTE: Palette = defaultPalette('light');

/** CSS custom properties for a palette; spread into `style` or use `paletteStyle`. */
export function paletteToVars(p: Palette): Record<string, string> {
  return {
    '--art-paper': p.paper,
    '--art-ink': p.ink,
    '--art-accent': p.accent,
    '--art-accent2': p.accent2,
    '--art-glow': p.glow,
  };
}

/** Inline style string of `paletteToVars`. */
export function paletteStyle(p: Palette): string {
  return Object.entries(paletteToVars(p))
    .map(([k, v]) => `${k}: ${v}`)
    .join('; ');
}

// ---------- extraction (DOM) ----------

const SAMPLE = 32;
const LOAD_TIMEOUT_MS = 6000;
const swatchCache = new Map<string, Promise<Swatch[]>>();

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.decoding = 'async';
    const timer = setTimeout(() => reject(new Error('timeout')), LOAD_TIMEOUT_MS);
    img.onload = () => {
      clearTimeout(timer);
      resolve(img);
    };
    img.onerror = () => {
      clearTimeout(timer);
      reject(new Error('load failed'));
    };
    img.src = src;
  });
}

async function sample(src: string): Promise<Swatch[]> {
  const img = await loadImage(src);
  const canvas = document.createElement('canvas');
  canvas.width = SAMPLE;
  canvas.height = SAMPLE;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) throw new Error('no 2d context');
  ctx.drawImage(img, 0, 0, SAMPLE, SAMPLE);
  // Throws SecurityError on a tainted (non-CORS) canvas.
  return quantise(ctx.getImageData(0, 0, SAMPLE, SAMPLE).data);
}

async function swatchesFor(url: string): Promise<Swatch[]> {
  const small = coverAt(url, SAMPLE, 1);
  const srcs = small && small !== url ? [small, url] : [url];
  for (const src of srcs) {
    try {
      const s = await sample(src);
      if (s.length) return s;
    } catch {
      /* try the next source */
    }
  }
  return [];
}

/**
 * Palette for a cover image, cached by URL. Never rejects: CORS, decode or canvas failures
 * resolve to the default palette. `theme` defaults to light (cream paper).
 */
export async function extractPalette(imageUrl: string, theme: PaletteTheme = 'light'): Promise<Palette> {
  if (!imageUrl || typeof document === 'undefined') return defaultPalette(theme);
  let pending = swatchCache.get(imageUrl);
  if (!pending) {
    pending = swatchesFor(imageUrl).catch(() => []);
    swatchCache.set(imageUrl, pending);
    if (swatchCache.size > 64) swatchCache.delete(swatchCache.keys().next().value!);
  }
  try {
    return paletteFromSwatches(await pending, theme);
  } catch {
    return defaultPalette(theme);
  }
}
