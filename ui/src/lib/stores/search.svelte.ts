import { getBackend, toIpcError, type IpcError, type Track } from '../ipc';
import { expandLabel as labelFor, sliceSections } from '../search-view';

export type SearchStatus = 'idle' | 'loading' | 'done' | 'error';

/** Rows shown per section before "More". */
export const COLLAPSED_ROWS = 4;

class SearchStore {
  query = $state('');
  /** The query the current results belong to. */
  lastQuery = $state('');
  results = $state<Track[]>([]);
  status = $state<SearchStatus>('idle');
  error = $state<IpcError | null>(null);
  showSongs = $state(true);
  showVideos = $state(true);
  expanded = $state(false);

  private requestId = 0;

  songs = $derived(this.results.filter((t) => !t.from_youtube));
  videos = $derived(this.results.filter((t) => t.from_youtube));
  hasMore = $derived(
    (this.showSongs && this.songs.length > COLLAPSED_ROWS) || (this.showVideos && this.videos.length > COLLAPSED_ROWS),
  );
  /** Rows each section shows right now, and how many the collapsed view hides. */
  view = $derived(
    sliceSections({
      songs: this.songs,
      videos: this.videos,
      showSongs: this.showSongs,
      showVideos: this.showVideos,
      expanded: this.expanded,
      collapsed: COLLAPSED_ROWS,
    }),
  );
  /** Label for the expand/collapse pill. */
  expandLabel = $derived(labelFor(this.expanded, this.view.hidden));

  async run(query: string = this.query): Promise<void> {
    const q = query.trim();
    if (!q) return;
    const id = ++this.requestId;
    this.status = 'loading';
    this.error = null;
    this.lastQuery = q;
    this.expanded = false;
    try {
      const backend = await getBackend();
      const found = await backend.search(q);
      if (id !== this.requestId) return; // a newer search started
      // Songs first, whatever order the backend used.
      this.results = [...found.filter((t) => !t.from_youtube), ...found.filter((t) => t.from_youtube)];
      this.status = 'done';
    } catch (error) {
      if (id !== this.requestId) return;
      this.error = toIpcError(error);
      this.results = [];
      this.status = 'error';
    }
  }

  retry(): Promise<void> {
    return this.run(this.lastQuery || this.query);
  }

  clear(): void {
    this.requestId++;
    this.query = '';
    this.lastQuery = '';
    this.results = [];
    this.status = 'idle';
    this.error = null;
    this.expanded = false;
  }
}

export const search = new SearchStore();
