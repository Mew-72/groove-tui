import { describe, expect, it } from 'vitest';
import {
  DEFAULT_PALETTE,
  buildPalette,
  contrast,
  defaultPalette,
  ensureContrast,
  ensureContrastHue,
  extractPalette,
  hexToRgb,
  hslToRgb,
  luminance,
  paletteFromSwatches,
  paletteStyle,
  paletteToVars,
  pickAccent,
  quantise,
  rgbToHex,
  rgbToHsl,
  type RGB,
} from './palette';

function pixels(...cols: [RGB, number][]): number[] {
  const out: number[] = [];
  for (const [[r, g, b], n] of cols) for (let i = 0; i < n; i++) out.push(r, g, b, 255);
  return out;
}

describe('colour maths', () => {
  it('round-trips hex', () => {
    expect(rgbToHex([59, 31, 110])).toBe('#3b1f6e');
    expect(hexToRgb('#3b1f6e')).toEqual([59, 31, 110]);
    expect(hexToRgb('#fff')).toEqual([255, 255, 255]);
  });
  it('computes WCAG luminance and contrast', () => {
    expect(luminance([0, 0, 0])).toBe(0);
    expect(luminance([255, 255, 255])).toBeCloseTo(1, 5);
    expect(contrast([0, 0, 0], [255, 255, 255])).toBeCloseTo(21, 3);
    expect(contrast([119, 119, 119], [255, 255, 255])).toBeCloseTo(4.48, 1);
  });
  it('round-trips hsl', () => {
    const [h, s, l] = rgbToHsl([200, 40, 90]);
    expect(hslToRgb(h, s, l)).toEqual([200, 40, 90]);
  });
  it('ensureContrast lifts a failing colour to the target ratio', () => {
    const bg: RGB = [243, 236, 223];
    const fixed = ensureContrast([200, 190, 180], bg, 4.5);
    expect(contrast(fixed, bg)).toBeGreaterThanOrEqual(4.5);
    const ok: RGB = [20, 20, 20];
    expect(ensureContrast(ok, bg)).toBe(ok);
    const dark: RGB = [14, 13, 17];
    expect(contrast(ensureContrast([40, 40, 60], dark, 4.5), dark)).toBeGreaterThanOrEqual(4.5);
  });
});

describe('ensureContrastHue', () => {
  it('keeps the hue while lifting contrast', () => {
    const bg: RGB = [20, 16, 30];
    const fg: RGB = [59, 31, 110];
    const out = ensureContrastHue(fg, bg, 3);
    expect(contrast(out, bg)).toBeGreaterThanOrEqual(3);
    expect(Math.abs(rgbToHsl(out)[0] - rgbToHsl(fg)[0])).toBeLessThan(4);
  });
});

describe('quantise', () => {
  it('buckets and orders by frequency, ignoring transparent pixels', () => {
    const data = pixels([[250, 10, 10], 30], [[10, 10, 250], 10]);
    data.push(0, 255, 0, 0); // transparent green: ignored
    const sw = quantise(data);
    expect(sw).toHaveLength(2);
    expect(sw[0]!.rgb).toEqual([250, 10, 10]);
    expect(sw[0]!.weight).toBeCloseTo(0.75);
    expect(sw[1]!.rgb).toEqual([10, 10, 250]);
  });
  it('returns [] for empty / fully transparent input', () => {
    expect(quantise([])).toEqual([]);
    expect(quantise([1, 2, 3, 0])).toEqual([]);
  });
  it('caps the swatch count', () => {
    const cols: [RGB, number][] = [];
    for (let i = 0; i < 20; i++) cols.push([[i * 12, 0, 0], 1]);
    expect(quantise(pixels(...cols), 5)).toHaveLength(5);
  });
});

describe('pickAccent', () => {
  it('prefers a saturated colour over a dominant grey', () => {
    const sw = quantise(pixels([[128, 128, 128], 70], [[220, 40, 60], 30]));
    const { accent, dominant } = pickAccent(sw);
    expect(dominant).toEqual([128, 128, 128]);
    expect(accent).toEqual([220, 40, 60]);
  });
  it('picks a contrasting hue for accent2', () => {
    const sw = quantise(pixels([[220, 40, 60], 40], [[230, 60, 70], 30], [[30, 90, 220], 30]));
    const { accent, accent2 } = pickAccent(sw);
    const ha = rgbToHsl(accent)[0];
    const hb = rgbToHsl(accent2)[0];
    const d = Math.min(Math.abs(ha - hb), 360 - Math.abs(ha - hb));
    expect(d).toBeGreaterThan(90);
  });
  it('keeps greyscale art neutral', () => {
    const sw = quantise(pixels([[240, 240, 240], 60], [[30, 30, 30], 40]));
    const { accent } = pickAccent(sw);
    expect(accent).toEqual([30, 30, 30]);
  });
  it('falls back for no swatches', () => {
    expect(pickAccent([]).accent).toEqual(hexToRgb('#3b1f6e'));
  });
});

describe('palette', () => {
  it('default palette is cream paper with deep purple accent', () => {
    expect(DEFAULT_PALETTE.isDark).toBe(false);
    const paper = hexToRgb(DEFAULT_PALETTE.paper);
    expect(luminance(paper)).toBeGreaterThan(0.7);
    const [h, s] = rgbToHsl(hexToRgb(DEFAULT_PALETTE.accent));
    expect(h).toBeGreaterThan(250);
    expect(h).toBeLessThan(290);
    expect(s).toBeGreaterThan(0.4);
  });
  it.each(['light', 'dark'] as const)('ink meets 4.5:1 on paper (%s) for many accents', (theme) => {
    for (let h = 0; h < 360; h += 30) {
      for (const l of [0.1, 0.5, 0.9]) {
        const p = buildPalette(hslToRgb(h, 0.9, l), hslToRgb(h + 120, 0.6, 0.5), theme);
        expect(contrast(hexToRgb(p.ink), hexToRgb(p.paper))).toBeGreaterThanOrEqual(4.5);
        expect(contrast(hexToRgb(p.accent), hexToRgb(p.paper))).toBeGreaterThanOrEqual(3);
        expect(p.isDark).toBe(theme === 'dark');
      }
    }
  });
  it('dark paper is very dark, light paper is cream', () => {
    const accent = hslToRgb(20, 0.9, 0.5);
    expect(luminance(hexToRgb(buildPalette(accent, accent, 'dark').paper))).toBeLessThan(0.03);
    expect(luminance(hexToRgb(buildPalette(accent, accent, 'light').paper))).toBeGreaterThan(0.7);
  });
  it('paletteFromSwatches([]) is the default', () => {
    expect(paletteFromSwatches([], 'dark')).toEqual(defaultPalette('dark'));
  });
  it('maps to CSS vars', () => {
    const vars = paletteToVars(DEFAULT_PALETTE);
    expect(Object.keys(vars)).toEqual(['--art-paper', '--art-ink', '--art-accent', '--art-accent2', '--art-glow']);
    expect(vars['--art-paper']).toBe(DEFAULT_PALETTE.paper);
    expect(paletteStyle(DEFAULT_PALETTE)).toContain(`--art-ink: ${DEFAULT_PALETTE.ink}`);
  });
  it('extractPalette resolves to the default without a DOM', async () => {
    await expect(extractPalette('https://lh3.googleusercontent.com/x=w544-h544')).resolves.toEqual(DEFAULT_PALETTE);
    await expect(extractPalette('', 'dark')).resolves.toEqual(defaultPalette('dark'));
  });
});
