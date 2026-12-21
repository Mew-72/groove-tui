import { describe, expect, it } from 'vitest';
import { SHORTCUTS } from '../../lib/shortcut-list';
import { NAV_ITEMS, navItem } from './nav-items';

describe('side menu items', () => {
  it('lists every page once, numbered 01-04 with keys 1-4', () => {
    expect(NAV_ITEMS.map((i) => i.page)).toEqual(['home', 'now', 'library', 'settings']);
    NAV_ITEMS.forEach((item, i) => {
      expect(item.no).toBe(String(i + 1).padStart(2, '0'));
      expect(item.key).toBe(String(i + 1));
    });
  });

  it('navItem finds the current page', () => {
    expect(navItem('library').no).toBe('03');
  });

  it('the shortcuts list documents the menu keys and no longer page cycling', () => {
    const keys = SHORTCUTS.map((s) => s.keys.join(' '));
    expect(keys).toContain('M');
    expect(keys).toContain('1 2 3 4');
    expect(keys).toContain('Shift M');
    expect(keys.some((k) => k.includes('PgUp') || k.includes('PgDn'))).toBe(false);
  });
});
