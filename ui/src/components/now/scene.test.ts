import { describe, expect, it } from 'vitest';
import { barcode, barcodeDigits, rpmTag, splitTitle, swatches } from './scene';
import { SLEEVE, SLEEVE_RIGHT, TUCK_DX, hiddenInSleeve } from '../turntable/sleeve';
import { PLATTER_RPM } from '../../lib/turntable-math';
import { RECORD_R, SPINDLE } from '../../lib/turntable-geometry';

describe('now scene helpers', () => {
  it('prints a stable barcode with guard bars', () => {
    const a = barcode('abc');
    expect(a).toEqual(barcode('abc'));
    expect(a[0]?.w).toBe(2);
    expect(a.at(-1)?.w).toBe(2);
    expect(barcodeDigits('abc')).toMatch(/^\d \d{5} \d{5} \d$/);
  });

  it('keeps only real colours in the swatch list', () => {
    expect(swatches({ paper: '#fff', ink: '', accent: 3 }).map((s) => s.key)).toEqual(['paper']);
  });

  it('splits the giant title into balanced lines at word boundaries', () => {
    expect(splitTitle('Hello')).toEqual(['Hello']);
    expect(splitTitle('Blue Monday')).toEqual(['Blue Monday']);
    expect(splitTitle('Everything In Its Right Place')).toEqual(['Everything In', 'Its Right Place']);
    expect(splitTitle('  Supercalifragilistic  ')).toEqual(['Supercalifragilistic']);
    const two = splitTitle('Smells Like Teen Spirit');
    expect(two).toHaveLength(2);
    expect(two.join(' ')).toBe('Smells Like Teen Spirit');
  });

  it('ties the rpm tag to the platter', () => {
    expect(rpmTag(true)).toContain(String(PLATTER_RPM));
    expect(rpmTag(false)).toContain('RPM 00');
  });
});

describe('sleeve geometry', () => {
  it('covers the record top to bottom', () => {
    expect(SLEEVE.y).toBeLessThanOrEqual(SPINDLE.y - RECORD_R);
    expect(SLEEVE.y + SLEEVE.h).toBeGreaterThanOrEqual(SPINDLE.y + RECORD_R);
  });
  it('tucks the record half into the open edge', () => {
    expect(SPINDLE.x + TUCK_DX).toBe(SLEEVE_RIGHT);
  });
  it('leaves the playing record clear of the sleeve', () => {
    expect(SPINDLE.x - RECORD_R).toBeGreaterThan(SLEEVE_RIGHT);
    expect(hiddenInSleeve(SPINDLE.x)).toBe(false);
  });
});
