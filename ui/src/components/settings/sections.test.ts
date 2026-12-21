import { describe, expect, it } from 'vitest';
import { SETTINGS_SECTIONS, isSectionId, sectionNumber, stepSection } from './sections';

describe('settings sections', () => {
  it('has the six sections in order', () => {
    expect(SETTINGS_SECTIONS.map((s) => s.id)).toEqual([
      'appearance',
      'playback',
      'library',
      'shortcuts',
      'cookies',
      'about',
    ]);
  });
  it('stepSection wraps at both ends', () => {
    expect(stepSection('appearance', 1)).toBe('playback');
    expect(stepSection('about', 1)).toBe('appearance');
    expect(stepSection('appearance', -1)).toBe('about');
  });
  it('numbers sections from 01', () => {
    expect(sectionNumber('appearance')).toBe('01');
    expect(sectionNumber('about')).toBe('06');
  });
  it('validates ids', () => {
    expect(isSectionId('library')).toBe(true);
    expect(isSectionId('nope')).toBe(false);
  });
});
