import { setResumeEnabled, resumeEnabled } from '../resume';

/** 'settings' is a full page of its own, outside the Home / Now / Library order. */
export type Page = 'home' | 'now' | 'library' | 'settings';
/** Pages in the Home / Now / Library order (transition direction, Settings' way back). */
export type CyclePage = Exclude<Page, 'settings'>;
export type Theme = 'dark' | 'light';
/** Stored theme choice. 'system' follows `prefers-color-scheme` (no key stored). */
export type ThemePref = 'system' | Theme;

export const THEME_KEY = 'groove.theme';
export const PAGES: CyclePage[] = ['home', 'now', 'library'];
export const PAGE_LABELS: Record<Page, string> = {
  home: 'Home',
  now: 'Now playing',
  library: 'Library',
  settings: 'Settings',
};

export type MotionPref = 'system' | 'reduce' | 'full';
export const MOTION_KEY = 'groove.motion';
/** '0' = cover-art colours off (default palette everywhere). Missing = on. */
export const COVER_COLORS_KEY = 'groove.coverColors';
/** '0' = pointer/scroll parallax off. Missing = on. */
export const PARALLAX_KEY = 'groove.parallax';

/** Effective reduced-motion flag for a stored choice and the OS preference. */
export function resolveReducedMotion(pref: MotionPref, systemReduced: boolean): boolean {
  return pref === 'system' ? systemReduced : pref === 'reduce';
}

/** Effective theme for a stored choice and the OS colour scheme. */
export function resolveTheme(pref: ThemePref, systemLight: boolean): Theme {
  return pref === 'system' ? (systemLight ? 'light' : 'dark') : pref;
}

export function parseThemePref(raw: string | null | undefined): ThemePref {
  return raw === 'light' || raw === 'dark' ? raw : 'system';
}

/** On/off flag stored as '1' / '0'; anything else is the default. */
export function parseFlag(raw: string | null | undefined, fallback: boolean): boolean {
  if (raw === '1') return true;
  if (raw === '0') return false;
  return fallback;
}

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** Write `value`, or remove the key when it is null (the default). */
function write(key: string, value: string | null): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    /* storage unavailable */
  }
}

function loadMotionPref(): MotionPref {
  const raw = read(MOTION_KEY);
  return raw === 'reduce' || raw === 'full' ? raw : 'system';
}

function initialTheme(): Theme {
  if (typeof document === 'undefined') return 'dark';
  const attr = document.documentElement.dataset.theme;
  return attr === 'light' ? 'light' : 'dark';
}

function setRootData(name: string, value: string): void {
  if (typeof document !== 'undefined') document.documentElement.dataset[name] = value;
}

export class UiStore {
  page = $state<Page>('home');
  /** The cycle page Settings was opened from; `closeSettings()` returns here. */
  previousPage = $state<CyclePage>('home');
  /** Direction of the last page change, for transitions. 1 = forward. */
  direction = $state<1 | -1>(1);
  /** The side navigation's full-height menu (components/nav/SideNav). */
  navOpen = $state(false);
  /** Effective theme on <html data-theme>. */
  theme = $state<Theme>(initialTheme());
  /** Stored theme choice. 'system' follows the OS. Persisted (`groove.theme`). */
  themePref = $state<ThemePref>(parseThemePref(read(THEME_KEY)));
  /** What the OS asks for (`prefers-color-scheme: light`). */
  systemLight = $state(false);
  /** Effective setting: true when motion should be reduced (OS preference or in-app choice). */
  reducedMotion = $state(false);
  /** In-app motion choice. 'system' follows `prefers-reduced-motion`. Persisted. */
  motionPref = $state<MotionPref>(loadMotionPref());
  /** What the OS asks for (`prefers-reduced-motion: reduce`). */
  systemReducedMotion = $state(false);
  /** Tint pages with colours pulled from the cover art. Persisted (`groove.coverColors`). */
  coverColors = $state(parseFlag(read(COVER_COLORS_KEY), true));
  /** Pointer / scroll parallax on poster scenes. Persisted (`groove.parallax`). */
  parallax = $state(parseFlag(read(PARALLAX_KEY), true));
  /** Restore the last song and position on launch. Persisted (`groove.resumeOnLaunch`). */
  resumeOnLaunch = $state(resumeEnabled());
  /** Text for the polite aria-live region. */
  announcement = $state('');
  /** Short-lived heads-up display text (volume, seek). */
  hud = $state<{ text: string; id: number } | null>(null);

  private hudTimer: ReturnType<typeof setTimeout> | undefined;

  init(): () => void {
    const mq = matchMedia('(prefers-reduced-motion: reduce)');
    const update = () => {
      this.systemReducedMotion = mq.matches;
      this.applyMotion();
    };
    update();
    mq.addEventListener('change', update);

    const light = matchMedia('(prefers-color-scheme: light)');
    const updateScheme = () => {
      this.systemLight = light.matches;
      if (this.themePref === 'system') this.applyTheme(resolveTheme('system', this.systemLight));
    };
    updateScheme();
    light.addEventListener('change', updateScheme);

    setRootData('parallax', this.parallax ? 'on' : 'off');
    return () => {
      mq.removeEventListener('change', update);
      light.removeEventListener('change', updateScheme);
    };
  }

  /** Set the in-app motion choice ('system' | 'reduce' | 'full') and persist it. */
  setMotionPref(pref: MotionPref): void {
    this.motionPref = pref;
    write(MOTION_KEY, pref === 'system' ? null : pref);
    this.applyMotion();
  }

  /** Flip reduced motion on/off. Picking what the OS already asks for goes back to 'system'. */
  toggleReducedMotion(): void {
    const want = !this.reducedMotion;
    this.setMotionPref(want === this.systemReducedMotion ? 'system' : want ? 'reduce' : 'full');
    this.announce(want ? 'Reduced motion on' : 'Reduced motion off');
  }

  private applyMotion(): void {
    this.reducedMotion = resolveReducedMotion(this.motionPref, this.systemReducedMotion);
    setRootData('motion', this.reducedMotion ? 'reduced' : 'full');
  }

  setCoverColors(on: boolean): void {
    this.coverColors = on;
    write(COVER_COLORS_KEY, on ? null : '0');
  }

  setParallax(on: boolean): void {
    this.parallax = on;
    write(PARALLAX_KEY, on ? null : '0');
    setRootData('parallax', on ? 'on' : 'off');
  }

  /** Turning this off also forgets the saved session. */
  setResumeOnLaunch(on: boolean): void {
    this.resumeOnLaunch = on;
    setResumeEnabled(on);
  }

  // ---- pages -----------------------------------------------------------------------

  go(page: Page): void {
    if (page === this.page) return;
    if (page === 'settings') return this.openSettings();
    const from = this.page;
    this.direction = from === 'settings' ? -1 : PAGES.indexOf(page) > PAGES.indexOf(from) ? 1 : -1;
    this.page = page;
    this.announce(`${PAGE_LABELS[page]} page`);
  }

  openNav(): void {
    this.navOpen = true;
  }

  closeNav(): void {
    this.navOpen = false;
  }

  toggleNav(): void {
    this.navOpen = !this.navOpen;
  }

  /**
   * Move one page forward or back in the Home / Now / Library order; no-op at the ends and on
   * Settings. No gesture or key calls it any more (the side menu and keys 1-4 jump directly).
   */
  step(delta: 1 | -1): boolean {
    if (this.page === 'settings') return false;
    const i = PAGES.indexOf(this.page);
    const next = PAGES[i + delta];
    if (!next) return false;
    this.go(next);
    return true;
  }

  /** Open the Settings page, remembering where we came from. */
  openSettings(): void {
    if (this.page === 'settings') return;
    this.previousPage = this.page;
    this.direction = 1;
    this.page = 'settings';
    this.announce('Settings page');
  }

  /** Leave Settings for the page it was opened from. Returns false when not on Settings. */
  closeSettings(): boolean {
    if (this.page !== 'settings') return false;
    this.direction = -1;
    this.page = this.previousPage;
    this.announce(`${PAGE_LABELS[this.page]} page`);
    return true;
  }

  toggleSettings(): void {
    if (this.page === 'settings') this.closeSettings();
    else this.openSettings();
  }

  // ---- theme -----------------------------------------------------------------------

  /** Set the stored theme choice ('system' | 'light' | 'dark'). */
  setThemePref(pref: ThemePref): void {
    this.themePref = pref;
    write(THEME_KEY, pref === 'system' ? null : pref);
    this.applyTheme(resolveTheme(pref, this.systemLight));
  }

  /** Pick an explicit light / dark theme (the 'T' key). */
  setTheme(theme: Theme): void {
    this.setThemePref(theme);
  }

  toggleTheme(): void {
    this.setTheme(this.theme === 'dark' ? 'light' : 'dark');
  }

  private applyTheme(theme: Theme): void {
    if (theme === this.theme) return;
    const apply = () => {
      this.theme = theme;
      setRootData('theme', theme);
    };
    if (typeof document === 'undefined') return apply();
    // View transitions cross-fade a snapshot of the old theme (opacity only).
    const doc = document as Document & { startViewTransition?: (cb: () => void) => unknown };
    if (!this.reducedMotion && typeof doc.startViewTransition === 'function') {
      doc.startViewTransition(apply);
    } else {
      apply();
    }
  }

  announce(text: string): void {
    // Re-set so screen readers repeat identical messages.
    this.announcement = '';
    queueMicrotask(() => (this.announcement = text));
  }

  flash(text: string): void {
    clearTimeout(this.hudTimer);
    this.hud = { text, id: (this.hud?.id ?? 0) + 1 };
    this.hudTimer = setTimeout(() => (this.hud = null), 1100);
  }
}

export const ui = new UiStore();
