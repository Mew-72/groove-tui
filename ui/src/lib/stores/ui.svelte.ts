export type Page = 'home' | 'now';
export type Theme = 'dark' | 'light';

const THEME_KEY = 'groove.theme';
export const PAGES: Page[] = ['home', 'now'];
export const PAGE_LABELS: Record<Page, string> = { home: 'Search', now: 'Now playing' };

function initialTheme(): Theme {
  if (typeof document === 'undefined') return 'dark';
  const attr = document.documentElement.dataset.theme;
  return attr === 'light' ? 'light' : 'dark';
}

class UiStore {
  page = $state<Page>('home');
  /** Direction of the last page change, for transitions. 1 = forward. */
  direction = $state<1 | -1>(1);
  theme = $state<Theme>(initialTheme());
  reducedMotion = $state(false);
  /** Text for the polite aria-live region. */
  announcement = $state('');
  /** Short-lived heads-up display text (volume, seek). */
  hud = $state<{ text: string; id: number } | null>(null);

  private hudTimer: ReturnType<typeof setTimeout> | undefined;

  init(): () => void {
    const mq = matchMedia('(prefers-reduced-motion: reduce)');
    const update = () => {
      this.reducedMotion = mq.matches;
      document.documentElement.dataset.motion = mq.matches ? 'reduced' : 'full';
    };
    update();
    mq.addEventListener('change', update);
    return () => mq.removeEventListener('change', update);
  }

  go(page: Page): void {
    if (page === this.page) return;
    this.direction = PAGES.indexOf(page) > PAGES.indexOf(this.page) ? 1 : -1;
    this.page = page;
    this.announce(`${PAGE_LABELS[page]} page`);
  }

  setTheme(theme: Theme): void {
    if (theme === this.theme) return;
    const apply = () => {
      this.theme = theme;
      document.documentElement.dataset.theme = theme;
      try {
        localStorage.setItem(THEME_KEY, theme);
      } catch {
        /* ignore */
      }
    };
    // View transitions cross-fade a snapshot of the old theme (opacity only).
    const doc = document as Document & { startViewTransition?: (cb: () => void) => unknown };
    if (!this.reducedMotion && typeof doc.startViewTransition === 'function') {
      doc.startViewTransition(apply);
    } else {
      apply();
    }
  }

  toggleTheme(): void {
    this.setTheme(this.theme === 'dark' ? 'light' : 'dark');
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
