import {
  getBackend,
  toIpcError,
  type Backend,
  type Library,
  type Playlist,
  type PlaylistKind,
  type Track,
  type Unlisten,
} from '../ipc';
import {
  EMPTY_LIBRARY,
  addToPlaylist,
  clearRecent,
  deletePlaylist,
  moveInPlaylist,
  normalizeName,
  removeFromPlaylist,
  renamePlaylist,
  setLiked,
} from '../library-ops';
import { shareText, sourceUrl } from '../library-view';
import { ui } from './ui.svelte';

export type LibrarySection = 'liked' | 'playlists' | 'recent';
export type PlaylistIntent = 'view' | 'rename' | 'edit';
export const LIBRARY_SECTIONS: LibrarySection[] = ['liked', 'playlists', 'recent'];
export const SECTION_LABELS: Record<LibrarySection, string> = {
  liked: 'Liked',
  playlists: 'Playlists',
  recent: 'Recent',
};

const SECTION_KEY = 'groove.librarySection';

function loadSection(): LibrarySection {
  try {
    const raw = localStorage.getItem(SECTION_KEY);
    if (raw === 'liked' || raw === 'playlists' || raw === 'recent') return raw;
  } catch {
    /* storage unavailable */
  }
  return 'liked';
}

/**
 * Liked songs, playlists and recently played, mirrored from the backend (library.json).
 * Edits are applied optimistically with library-ops (same rules as the backend), then replaced
 * by the backend's returned Library. `library://changed` keeps it in sync with backend-side
 * changes (a recorded play) and with the mini player window.
 */
class LibraryStore {
  liked = $state.raw<Library['liked']>([]);
  playlists = $state.raw<Playlist[]>([]);
  recent = $state.raw<Library['recent']>([]);
  ready = $state(false);
  /** Active Library section (persisted). */
  section = $state<LibrarySection>(loadSection());
  /** Playlist shown in detail inside the Playlists section, or null for the grid. */
  openPlaylistId = $state<string | null>(null);
  /** What the detail view should do on open (not reactive: read once via takeOpenIntent). */
  private openIntent: PlaylistIntent = 'view';

  private likedIds = $derived(new Set(this.liked.map((e) => e.track.id)));
  openPlaylist = $derived(this.playlists.find((p) => p.id === this.openPlaylistId) ?? null);

  private backend: Backend | null = null;
  private unlisten: Unlisten | null = null;

  /** Loads the library and subscribes to changes. Returns a disposer. */
  init(): () => void {
    let disposed = false;
    void (async () => {
      const backend = await getBackend();
      if (disposed) return;
      this.backend = backend;
      const off = await backend.listen('library://changed', (lib) => this.apply(lib));
      if (disposed) {
        off();
        return;
      }
      this.unlisten = off;
      try {
        this.apply(await backend.library_get());
      } catch (error) {
        this.fail(error);
      }
      this.ready = true;
    })();
    return () => {
      disposed = true;
      this.unlisten?.();
      this.unlisten = null;
    };
  }

  isLiked(trackId: string | null | undefined): boolean {
    return !!trackId && this.likedIds.has(trackId);
  }

  playlist(id: string): Playlist | null {
    return this.playlists.find((p) => p.id === id) ?? null;
  }

  setSection(section: LibrarySection): void {
    this.section = section;
    if (section !== 'playlists') this.openPlaylistId = null;
    try {
      localStorage.setItem(SECTION_KEY, section);
    } catch {
      /* ignore */
    }
  }

  /** Opens a playlist; `intent` asks the detail view to start renaming or editing songs. */
  openPlaylistDetail(id: string | null, intent: PlaylistIntent = 'view'): void {
    this.openPlaylistId = id;
    this.openIntent = id ? intent : 'view';
  }

  /** Reads and resets the pending open intent (the detail view calls this once). */
  takeOpenIntent(): PlaylistIntent {
    const intent = this.openIntent;
    this.openIntent = 'view';
    return intent;
  }

  // ---- edits ---------------------------------------------------------------------------

  setLiked(track: Track, liked: boolean): Promise<void> {
    return this.edit(
      (lib) => setLiked(lib, track, liked, Date.now()),
      (b) => b.library_set_liked(track, liked),
    );
  }

  toggleLike(track: Track): Promise<void> {
    const liked = !this.isLiked(track.id);
    ui.flash(liked ? 'Liked' : 'Removed from Liked');
    return this.setLiked(track, liked);
  }

  /** Creates a playlist and returns its id, or null if the name is blank or the call failed. */
  async createPlaylist(name: string, tracks: Track[] = [], kind: PlaylistKind = 'user'): Promise<string | null> {
    if (!normalizeName(name)) return null;
    const backend = await this.getBackend();
    try {
      const lib = await backend.playlist_create(name, tracks, kind);
      this.apply(lib);
      return lib.playlists[0]?.id ?? null;
    } catch (error) {
      this.fail(error);
      return null;
    }
  }

  renamePlaylist(id: string, name: string): Promise<void> {
    if (!normalizeName(name)) return Promise.resolve();
    return this.edit(
      (lib) => renamePlaylist(lib, id, name, Date.now()),
      (b) => b.playlist_rename(id, name),
    );
  }

  deletePlaylist(id: string): Promise<void> {
    if (this.openPlaylistId === id) this.openPlaylistId = null;
    return this.edit(
      (lib) => deletePlaylist(lib, id),
      (b) => b.playlist_delete(id),
    );
  }

  addToPlaylist(id: string, track: Track): Promise<void> {
    return this.edit(
      (lib) => addToPlaylist(lib, id, track, Date.now()),
      (b) => b.playlist_add(id, track),
    );
  }

  removeFromPlaylist(id: string, trackId: string): Promise<void> {
    return this.edit(
      (lib) => removeFromPlaylist(lib, id, trackId, Date.now()),
      (b) => b.playlist_remove(id, trackId),
    );
  }

  /** Moves a song inside a playlist to index `to` (clamped). */
  moveInPlaylist(id: string, trackId: string, to: number): Promise<void> {
    return this.edit(
      (lib) => moveInPlaylist(lib, id, trackId, to, Date.now()),
      (b) => b.playlist_move(id, trackId, to),
    );
  }

  clearRecent(): Promise<void> {
    return this.edit(clearRecent, (b) => b.recent_clear());
  }

  /** Opens a song's YouTube / YouTube Music page in the system browser. */
  async openSource(track: Track): Promise<void> {
    const backend = await this.getBackend();
    try {
      await backend.open_external(sourceUrl(track));
    } catch (error) {
      this.fail(error);
    }
  }

  /** Copies a playlist (name + one linked line per song) to the clipboard. */
  async sharePlaylist(id: string): Promise<boolean> {
    const p = this.playlist(id);
    if (!p) return false;
    try {
      await navigator.clipboard.writeText(shareText(p));
      ui.flash('Playlist copied');
      ui.announce(`Copied ${p.name} to the clipboard`);
      return true;
    } catch {
      ui.flash('Could not copy the playlist');
      return false;
    }
  }

  // ---- internals -----------------------------------------------------------------------

  private snapshot(): Library {
    return { liked: this.liked, playlists: this.playlists, recent: this.recent };
  }

  private apply(lib: Library): void {
    this.liked = lib.liked ?? EMPTY_LIBRARY.liked;
    this.playlists = lib.playlists ?? EMPTY_LIBRARY.playlists;
    this.recent = lib.recent ?? EMPTY_LIBRARY.recent;
    if (this.openPlaylistId && !this.playlists.some((p) => p.id === this.openPlaylistId)) {
      this.openPlaylistId = null;
    }
  }

  private async getBackend(): Promise<Backend> {
    if (!this.backend) this.backend = await getBackend();
    return this.backend;
  }

  /** Optimistic local edit, then the backend's authoritative Library (rolled back on failure). */
  private async edit(local: (lib: Library) => Library, remote: (b: Backend) => Promise<Library>): Promise<void> {
    const before = this.snapshot();
    try {
      this.apply(local(before));
    } catch {
      /* the backend will report the real error */
    }
    const backend = await this.getBackend();
    try {
      this.apply(await remote(backend));
    } catch (error) {
      this.apply(before);
      this.fail(error);
    }
  }

  private fail(error: unknown): void {
    ui.flash(toIpcError(error).message);
  }
}

export const library = new LibraryStore();
