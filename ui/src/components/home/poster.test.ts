import { describe, expect, it } from 'vitest';
import { RPM_SECONDS, WORDMARK, barcode, barcodeDigits, hash32, plate, swatches } from './poster';

describe('poster helpers', () => {
  it('spells the wordmark', () => {
    expect(WORDMARK.join('')).toBe('GROOVE/33');
  });

  it('spins at 33 1/3 rpm', () => {
    expect(RPM_SECONDS).toBeCloseTo(1.8, 5);
  });

  it('hashes stably', () => {
    expect(hash32('abc')).toBe(hash32('abc'));
    expect(hash32('abc')).not.toBe(hash32('abd'));
  });

  it('prints the same barcode for the same seed, with guard bars', () => {
    const a = barcode('track-1');
    expect(a).toEqual(barcode('track-1'));
    expect(a).toHaveLength(30);
    expect(a[0]?.w).toBe(2);
    expect(a[a.length - 1]?.w).toBe(2);
    for (const b of a) {
      expect(b.w).toBeGreaterThanOrEqual(1);
      expect(b.w).toBeLessThanOrEqual(3);
      expect(b.gap).toBeGreaterThanOrEqual(1);
      expect(b.gap).toBeLessThanOrEqual(2);
    }
    expect(barcode('')).toEqual(barcode('groove33'));
  });

  it('groups barcode digits like a UPC', () => {
    expect(barcodeDigits('x')).toMatch(/^\d \d{5} \d{5} \d$/);
  });

  it('lists only real colour swatches', () => {
    expect(swatches(null)).toEqual([]);
    const s = swatches({ paper: '#f3ecdf', ink: '#111', accent: '', glow: 3 });
    expect(s.map((x) => x.key)).toEqual(['paper', 'ink']);
    expect(s[0]?.value).toBe('#F3ECDF');
  });

  it('numbers plates from 01', () => {
    expect(plate(0)).toBe('01');
    expect(plate(11)).toBe('12');
    expect(plate(-2)).toBe('01');
  });
});
