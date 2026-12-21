import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { RESUME_KEY, RESUME_PREF_KEY, resumeEnabled, setResumeEnabled } from '../resume';
import {
  COVER_COLORS_KEY,
  PAGES,
  PARALLAX_KEY,
  THEME_KEY,
  UiStore,
  parseFlag,
  parseThemePref,
  resolveTheme,
} from './ui.svelte';

class MemoryStorage {
  private map = new Map<string, string>();
  getItem(k: string) {
    return this.map.has(k) ? this.map.get(k)! : null;
  }
  setItem(k: string, v: string) {
    this.map.set(k, String(v));
  }
  removeItem(k: string) {
    this.map.delete(k);
  }
  clear() {
    this.map.clear();
  }
}

let storage: MemoryStorage;
beforeEach(() => {
  storage = new MemoryStorage();
  vi.stubGlobal('localStorage', storage);
});
afterEach(() => vi.unstubAllGlobals());

describe('pref parsing', () => {
  it('theme: light / dark kept, anything else is system', () => {
    expect(parseThemePref('light')).toBe('light');
    expect(parseThemePref('dark')).toBe('dark');
    expect(parseThemePref(null)).toBe('system');
    expect(parseThemePref('sepia')).toBe('system');
  });
  it('resolveTheme follows the OS only for system', () => {
    expect(resolveTheme('system', true)).toBe('light');
    expect(resolveTheme('system', false)).toBe('dark');
    expect(resolveTheme('dark', true)).toBe('dark');
    expect(resolveTheme('light', false)).toBe('light');
  });
  it('flags: 1 / 0, else the default', () => {
    expect(parseFlag('1', false)).toBe(true);
    expect(parseFlag('0', true)).toBe(false);
    expect(parseFlag(null, true)).toBe(true);
    expect(parseFlag('yes', false)).toBe(false);
  });
});

describe('pref persistence', () => {
  it('cover colours and parallax default on, store only the off state', () => {
    const ui = new UiStore();
    expect(ui.coverColors).toBe(true);
    expect(ui.parallax).toBe(true);
    ui.setCoverColors(false);
    ui.setParallax(false);
    expect(storage.getItem(COVER_COLORS_KEY)).toBe('0');
    expect(storage.getItem(PARALLAX_KEY)).toBe('0');
    const again = new UiStore();
    expect(again.coverColors).toBe(false);
    expect(again.parallax).toBe(false);
    again.setCoverColors(true);
    again.setParallax(true);
    expect(storage.getItem(COVER_COLORS_KEY)).toBeNull();
    expect(storage.getItem(PARALLAX_KEY)).toBeNull();
  });
  it('theme: explicit choices are stored, system removes the key', () => {
    const ui = new UiStore();
    ui.setThemePref('light');
    expect(storage.getItem(THEME_KEY)).toBe('light');
    expect(ui.theme).toBe('light');
    expect(new UiStore().themePref).toBe('light');
    ui.setThemePref('system');
    expect(storage.getItem(THEME_KEY)).toBeNull();
    expect(ui.theme).toBe('dark'); // systemLight is false outside init()
  });
  it('toggleTheme picks an explicit theme', () => {
    const ui = new UiStore();
    ui.toggleTheme();
    expect(ui.themePref).toBe('light');
    ui.toggleTheme();
    expect(ui.themePref).toBe('dark');
  });
  it('resume on launch: on by default; off forgets the saved session', () => {
    expect(resumeEnabled()).toBe(true);
    storage.setItem(RESUME_KEY, '{"v":1}');
    const ui = new UiStore();
    ui.setResumeOnLaunch(false);
    expect(resumeEnabled()).toBe(false);
    expect(storage.getItem(RESUME_PREF_KEY)).toBe('0');
    expect(storage.getItem(RESUME_KEY)).toBeNull();
    setResumeEnabled(true);
    expect(storage.getItem(RESUME_PREF_KEY)).toBeNull();
    expect(new UiStore().resumeOnLaunch).toBe(true);
  });
});

describe('settings page navigation', () => {
  it('is not part of the swipe cycle', () => {
    expect(PAGES).not.toContain('settings');
  });
  it('opens from any page and closes back to it', () => {
    const ui = new UiStore();
    ui.go('library');
    ui.openSettings();
    expect(ui.page).toBe('settings');
    expect(ui.previousPage).toBe('library');
    expect(ui.direction).toBe(1);
    expect(ui.closeSettings()).toBe(true);
    expect(ui.page).toBe('library');
    expect(ui.direction).toBe(-1);
  });
  it('go("settings") is openSettings; opening twice keeps the first origin', () => {
    const ui = new UiStore();
    ui.go('now');
    ui.go('settings');
    ui.openSettings();
    expect(ui.previousPage).toBe('now');
    ui.toggleSettings();
    expect(ui.page).toBe('now');
  });
  it('step does nothing on Settings', () => {
    const ui = new UiStore();
    ui.openSettings();
    expect(ui.step(1)).toBe(false);
    expect(ui.step(-1)).toBe(false);
    expect(ui.page).toBe('settings');
  });
  it('closeSettings is a no-op elsewhere; go() from Settings to a page works', () => {
    const ui = new UiStore();
    expect(ui.closeSettings()).toBe(false);
    expect(ui.page).toBe('home');
    ui.openSettings();
    ui.go('library');
    expect(ui.page).toBe('library');
    expect(ui.direction).toBe(-1);
  });
});
