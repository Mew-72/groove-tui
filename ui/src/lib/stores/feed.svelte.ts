/**
 * Home feed data: Quick picks and "Because you listened to" (radio of a seed song), New releases
 * and Top charts. Fetched lazily the first time Home shows, one request at a time, and kept for
 * 30 minutes (`FEED_STALE_MS`); `refresh()` refetches everything. A failure only marks its own
 * shelf (`status: 'error'`) and keeps any older data on show. Radio and album track lists opened
 * from a card (mixes, albums) are cached here too.
 */
import { dedupeTracks, isStale, pickSeeds } from '../feed-build';
import { getBackend, toIpcError, type FeedAlbum, type IpcError, type Track } from '../ipc';
import { library } from './library.svelte';

export type ShelfStatus = 'idle' | 'loading' | 'done' | 'error';
export type ShelfKey = 'picks' | 'because' | 'releases' | 'charts';

export interface ShelfState<T> {
  status: ShelfStatus;
  data: T;
  error: IpcError | null;
  /** unix ms of the last successful fetch (0 = never). */
  at: number;
  /** The seed track the data belongs to (radio shelves). */
  seed: Track | null;
}

function empty<T>(data: T): ShelfState<T> {
  return { status: 'idle', data, error: null, at: 0, seed: null };
}

interface Cached {
  at: number;
  tracks: Track[];
}

const ORDER: ShelfKey[] = ['picks', 'because', 'releases', 'charts'];

class FeedStore {
  picks = $state<ShelfState<Track[]>>(empty([]));
  because = $state<ShelfState<Track[]>>(empty([]));
  releases = $state<ShelfState<FeedAlbum[]>>(empty([]));
  charts = $state<ShelfState<Track[]>>(empty([]));
  /** True while any shelf request is in flight. */
  busy = $state(false);

  /** One random draw per session, so a liked-song seed does not change on every visit. */
  private rand = Math.random();
  private running: Promise<void> | null = null;
  private again = false;
  private force = false;
  private radioCache = new Map<string, Cached>();
  private albumCache = new Map<string, Cached>();

  /**
   * Fetches what is missing, stale, failed or seeded by a different song. Safe to call often:
   * concurrent calls join the running pass (and schedule one more if asked to force).
   */
  ensure(force = false): Promise<void> {
    if (force) this.force = true;
    if (this.running) {
      this.again = true;
      return this.running;
    }
    this.running = (async () => {
      try {
        do {
          this.again = false;
          const forced = this.force;
          this.force = false;
          await this.pass(forced);
        } while (this.again && this.force);
      } finally {
        this.running = null;
        this.busy = false;
      }
    })();
    return this.running;
  }

  refresh(): Promise<void> {
    return this.ensure(true);
  }

  /** Refetch one shelf (its Retry button). */
  async retry(key: ShelfKey): Promise<void> {
    await this.running;
    this.busy = true;
    try {
      await this.load(key, true);
    } finally {
      this.busy = false;
    }
  }

  /** A mix seeded by `track` (cached 30 min). The seed itself is not included. */
  async radio(track: Track): Promise<Track[]> {
    const hit = this.radioCache.get(track.id);
    if (hit && !isStale(hit.at, Date.now())) return hit.tracks;
    const backend = await getBackend();
    const tracks = dedupeTracks(await backend.feedRadio(track.id), [track.id]);
    this.radioCache.set(track.id, { at: Date.now(), tracks });
    return tracks;
  }

  /** An album's tracks in order (cached 30 min). */
  async album(albumId: string): Promise<Track[]> {
    const hit = this.albumCache.get(albumId);
    if (hit && !isStale(hit.at, Date.now())) return hit.tracks;
    const backend = await getBackend();
    const tracks = await backend.feedAlbum(albumId);
    this.albumCache.set(albumId, { at: Date.now(), tracks });
    return tracks;
  }

  // ---- internals -----------------------------------------------------------------------

  private async pass(force: boolean): Promise<void> {
    for (const key of ORDER) await this.load(key, force);
  }

  private shelf(key: ShelfKey): ShelfState<Track[] | FeedAlbum[]> {
    return this[key];
  }

  private seedFor(key: ShelfKey): Track | null {
    if (key !== 'picks' && key !== 'because') return null;
    return pickSeeds(library.recent, library.liked, this.rand)[key];
  }

  private async load(key: ShelfKey, force: boolean): Promise<void> {
    const current = this.shelf(key);
    const radio = key === 'picks' || key === 'because';
    const seed = this.seedFor(key);
    if (radio && !seed) {
      // No history to seed it: the shelf hides.
      this[key as 'picks' | 'because'] = empty([]);
      return;
    }
    const sameSeed = !radio || current.seed?.id === seed?.id;
    const fresh = current.status === 'done' && sameSeed && !isStale(current.at, Date.now());
    if (fresh && !force) return;

    this.busy = true;
    // Stale-while-revalidate: whatever is on show stays (with its own seed, so the label still
    // matches the rows) until the new result lands. Skeletons only when there is nothing yet.
    const hasData = current.data.length > 0;
    this.set(
      key,
      sameSeed || hasData ? { ...current, status: 'loading', error: null } : { ...empty([]), status: 'loading', seed },
    );
    try {
      const backend = await getBackend();
      let data: Track[] | FeedAlbum[];
      if (key === 'releases') data = await backend.feedNewReleases();
      else if (key === 'charts') data = dedupeTracks(await backend.feedCharts());
      else data = dedupeTracks(await backend.feedRadio(seed!.id), [seed!.id]);
      if (radio && seed) this.radioCache.set(seed.id, { at: Date.now(), tracks: data as Track[] });
      this.set(key, { status: 'done', data, error: null, at: Date.now(), seed });
    } catch (error) {
      const prev = this.shelf(key);
      // Keep older data for the same seed on show; the error still surfaces with its Retry.
      // Older rows keep the seed they belong to; with nothing on show the new seed labels the error.
      const keepSeed = prev.data.length > 0 ? prev.seed : (seed ?? prev.seed);
      this.set(key, { ...prev, status: 'error', error: toIpcError(error), seed: keepSeed });
    }
  }

  private set(key: ShelfKey, value: ShelfState<Track[] | FeedAlbum[]>): void {
    if (key === 'releases') this.releases = value as ShelfState<FeedAlbum[]>;
    else this[key] = value as ShelfState<Track[]>;
  }
}

export const feed = new FeedStore();
