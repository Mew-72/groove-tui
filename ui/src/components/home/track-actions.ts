/**
 * Play / queue actions shared by the Home feed cards, with the same announcements and HUD
 * flashes as the search result rows.
 */
import { cleanTitle } from '../../lib/format';
import type { Track } from '../../lib/ipc';
import { library } from '../../lib/stores/library.svelte';
import { player } from '../../lib/stores/player.svelte';
import { ui } from '../../lib/stores/ui.svelte';

export function displayTitle(track: Track): string {
  return track.from_youtube ? cleanTitle(track.title) : track.title;
}

/** Play `track`, or pause / resume it when it is already the current song. */
export function playTrack(track: Track): void {
  if (player.track?.id === track.id && (player.status === 'playing' || player.status === 'paused')) {
    void player.togglePlay();
    return;
  }
  void player.play(track);
  ui.announce(`Loading ${displayTitle(track)}`);
}

export function playTrackNext(track: Track): void {
  void player.playNext(track);
  ui.announce(`${displayTitle(track)} will play next`);
  ui.flash('Playing next');
}

export function queueTrack(track: Track): void {
  void player.enqueue(track);
  ui.announce(`Added ${displayTitle(track)} to the queue`);
  ui.flash('Added to queue');
}

/** Play a whole list from its first song; the rest becomes the queue. */
export function playList(tracks: Track[], name: string): void {
  if (tracks.length === 0) return;
  void player.playAll(tracks, 0);
  ui.announce(`Playing ${name}`);
}

/** Append a whole list to the queue, in order. */
export async function queueList(tracks: Track[], name: string): Promise<void> {
  if (tracks.length === 0) return;
  ui.flash(`Queued ${tracks.length} ${tracks.length === 1 ? 'song' : 'songs'}`);
  ui.announce(`Added ${name} to the queue`);
  for (const t of tracks) await player.enqueue(t);
}

/** Open Liked or one playlist on the Library page. */
export function openInLibrary(playlistId: string | null): void {
  if (playlistId) {
    library.setSection('playlists');
    library.openPlaylistDetail(playlistId);
  } else {
    library.setSection('liked');
  }
  ui.go('library');
}
