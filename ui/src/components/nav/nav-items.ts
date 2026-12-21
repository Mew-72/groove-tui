/** The side menu's pages, in index order. Key `n` (1-4) jumps to item n (lib/shortcuts PAGE_KEYS). */
import type { Page } from '../../lib/stores/ui.svelte';

export interface NavItem {
  page: Page;
  /** Index number shown beside the name, "01".."04". */
  no: string;
  label: string;
  /** Tiny tracked caption under / beside the name. */
  hint: string;
  /** The number key that jumps here. */
  key: string;
}

export const NAV_ITEMS: readonly NavItem[] = [
  { page: 'home', no: '01', label: 'Home', hint: 'Search · The feed', key: '1' },
  { page: 'now', no: '02', label: 'Now playing', hint: 'The deck · Lyrics', key: '2' },
  { page: 'library', no: '03', label: 'Library', hint: 'Liked · Playlists · Recent', key: '3' },
  { page: 'settings', no: '04', label: 'Settings', hint: 'Preferences', key: '4' },
];

export function navItem(page: Page): NavItem {
  return NAV_ITEMS.find((i) => i.page === page) ?? NAV_ITEMS[0]!;
}
