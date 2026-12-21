import { lyricsStore } from './stores/lyrics.svelte';
import { player } from './stores/player.svelte';
import { shortcutsHelp } from './stores/shortcuts-help.svelte';
import { ui, type Page } from './stores/ui.svelte';
import { SHORTCUTS as SHORTCUT_LIST, keysText } from './shortcut-list';

/** Flat one-line form, for compact lists (e.g. the Now Playing fold menu). */
export const SHORTCUTS: Array<{ keys: string; action: string }> = SHORTCUT_LIST.map((s) => ({
  keys: keysText(s),
  action: s.action,
}));

/** Number keys jump straight to a page (the side menu shows the same 01-04). */
export const PAGE_KEYS: Readonly<Record<string, Page>> = { '1': 'home', '2': 'now', '3': 'library', '4': 'settings' };

const TYPING = new Set(['INPUT', 'TEXTAREA', 'SELECT']);

function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return TYPING.has(target.tagName) || target.isContentEditable;
}

/** Elements that already react to Space/Enter/arrows themselves. */
function handlesOwnKeys(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.closest('button, a[href], summary, [role="slider"], [role="listbox"], [role="menu"]') !== null;
}

export function installShortcuts(focusSearch: () => void): () => void {
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey) return;
    if (isTyping(e.target)) return;
    // A modal dialog or an open menu owns the keyboard (its own Esc / arrows / Tab).
    if (e.target instanceof HTMLElement && e.target.closest('dialog[open], [popover]')) return;

    switch (e.key) {
      case '?':
        e.preventDefault();
        shortcutsHelp.toggle();
        return;
      case ' ':
      case 'Spacebar':
        if (handlesOwnKeys(e.target)) return;
        e.preventDefault();
        void player.togglePlay();
        return;
      case 'ArrowLeft':
      case 'ArrowRight': {
        if (e.target instanceof HTMLElement && e.target.closest('[role="slider"], [role="menu"]')) return;
        e.preventDefault();
        const forward = e.key === 'ArrowRight';
        if (e.shiftKey) {
          void (forward ? player.next() : player.previous());
        } else if (player.track) {
          void player.seekBy(forward ? 5 : -5);
          ui.flash(forward ? '+5 s' : '−5 s');
        }
        return;
      }
      case 'ArrowUp':
      case 'ArrowDown': {
        if (e.target instanceof HTMLElement && e.target.closest('[role="slider"], [role="listbox"], [role="menu"]')) return;
        e.preventDefault();
        const step = e.key === 'ArrowUp' ? 0.05 : -0.05;
        void player.setVolume(player.volume + step);
        ui.flash(`Volume ${Math.round(player.volume * 100)}%`);
        return;
      }
      case 'm':
      case 'M':
        // M: the side menu. Shift+M: mute.
        if (e.shiftKey) {
          void player.toggleMute().then(() =>
            ui.flash(player.muted ? 'Muted' : `Volume ${Math.round(player.volume * 100)}%`),
          );
        } else {
          e.preventDefault();
          ui.toggleNav();
        }
        return;
      case '1':
      case '2':
      case '3':
      case '4': {
        const page = PAGE_KEYS[e.key];
        if (!page) return;
        e.preventDefault();
        ui.go(page);
        return;
      }
      case 't':
      case 'T':
        ui.toggleTheme();
        return;
      case 'r':
      case 'R':
        void player.cycleRepeat().then(() => ui.flash(`Repeat ${player.repeat}`));
        return;
      case 's':
      case 'S':
        if (player.queue.length < 2) {
          ui.flash('Nothing to shuffle');
          return;
        }
        void player.shuffleQueue();
        ui.flash('Queue shuffled');
        return;
      case 'l':
      case 'L':
        lyricsStore.toggle();
        ui.flash(lyricsStore.open ? 'Lyrics on' : 'Lyrics off');
        return;
      case '/':
        e.preventDefault();
        focusSearch();
        return;
      case 'Escape':
        // Menus and dialogs returned above; Esc on the Settings page goes back.
        if (ui.closeSettings()) e.preventDefault();
        return;
    }
  };
  window.addEventListener('keydown', onKeyDown);
  return () => window.removeEventListener('keydown', onKeyDown);
}
