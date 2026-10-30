import { lyricsStore } from './stores/lyrics.svelte';
import { player } from './stores/player.svelte';
import { ui } from './stores/ui.svelte';

export const SHORTCUTS: Array<{ keys: string; action: string }> = [
  { keys: 'Space', action: 'Play / pause' },
  { keys: '← / →', action: 'Seek 5 s' },
  { keys: 'Shift + ← / →', action: 'Previous / next track' },
  { keys: '↑ / ↓', action: 'Volume' },
  { keys: 'M', action: 'Mute' },
  { keys: '/', action: 'Search' },
  { keys: 'T', action: 'Light / dark theme' },
  { keys: 'L', action: 'Lyrics on / off' },
  { keys: 'Esc', action: 'Close menus, clear search' },
];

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

    switch (e.key) {
      case ' ':
      case 'Spacebar':
        if (handlesOwnKeys(e.target)) return;
        e.preventDefault();
        void player.togglePlay();
        return;
      case 'ArrowLeft':
      case 'ArrowRight': {
        if (e.target instanceof HTMLElement && e.target.closest('[role="slider"]')) return;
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
        if (e.target instanceof HTMLElement && e.target.closest('[role="slider"], [role="listbox"]')) return;
        e.preventDefault();
        const step = e.key === 'ArrowUp' ? 0.05 : -0.05;
        void player.setVolume(player.volume + step);
        ui.flash(`Volume ${Math.round(player.volume * 100)}%`);
        return;
      }
      case 'm':
      case 'M':
        void player.toggleMute();
        ui.flash(player.muted ? 'Muted' : `Volume ${Math.round(player.volume * 100)}%`);
        return;
      case 't':
      case 'T':
        ui.toggleTheme();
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
    }
  };
  window.addEventListener('keydown', onKeyDown);
  return () => window.removeEventListener('keydown', onKeyDown);
}
