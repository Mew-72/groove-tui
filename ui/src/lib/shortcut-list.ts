/** The app's keyboard shortcuts, as shown in the shortcuts dialog. Pure data, no stores. */

export type ShortcutGroup = 'Playback' | 'Navigation' | 'View';

export interface Shortcut {
  keys: string[];
  action: string;
  group: ShortcutGroup;
}

export const SHORTCUTS: Shortcut[] = [
  { keys: ['Space'], action: 'Play / pause', group: 'Playback' },
  { keys: ['←', '→'], action: 'Seek 5 s back / forward', group: 'Playback' },
  { keys: ['Shift', '←', '→'], action: 'Previous / next track', group: 'Playback' },
  { keys: ['↑', '↓'], action: 'Volume up / down', group: 'Playback' },
  { keys: ['Shift', 'M'], action: 'Mute', group: 'Playback' },
  { keys: ['R'], action: 'Repeat off / all / one', group: 'Playback' },
  { keys: ['S'], action: 'Shuffle queue', group: 'Playback' },
  { keys: ['/'], action: 'Search', group: 'Navigation' },
  { keys: ['M'], action: 'Open / close the menu', group: 'Navigation' },
  { keys: ['1', '2', '3', '4'], action: 'Home / Now playing / Library / Settings', group: 'Navigation' },
  { keys: ['Esc'], action: 'Close menus and dialogs, clear search, leave Settings', group: 'Navigation' },
  { keys: ['T'], action: 'Light / dark theme', group: 'View' },
  { keys: ['L'], action: 'Lyrics on / off', group: 'View' },
  { keys: ['?'], action: 'Show this list', group: 'View' },
];

/** One-line key text, e.g. "Shift + ← / →" or "1 / 2 / 3 / 4". */
export function keysText(s: Shortcut): string {
  const [first, ...rest] = s.keys;
  if (first === 'Shift' && rest.length > 0) return `Shift + ${rest.join(' / ')}`;
  return s.keys.join(' / ');
}

export const GROUP_ORDER: ShortcutGroup[] = ['Playback', 'Navigation', 'View'];

export function groupShortcuts(list: Shortcut[] = SHORTCUTS): Array<{ group: ShortcutGroup; items: Shortcut[] }> {
  return GROUP_ORDER.map((group) => ({ group, items: list.filter((s) => s.group === group) })).filter(
    (g) => g.items.length > 0,
  );
}
