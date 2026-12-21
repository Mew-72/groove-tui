/**
 * Mock backend so the whole UI runs with `npm run dev` and no Rust.
 *
 * It simulates search latency, the loading -> playing sequence, position events (~20 Hz,
 * with timing jitter), level events (~30 Hz) and auto-advance through the queue.
 *
 * Magic search queries for testing states:
 *   "!empty"    no results
 *   "!offline"  search fails with a network error
 *   "!bot"      search fails with the YouTube bot check
 *   "!botplay"  results whose playback fails with the bot check
 *   "!slow"     normal results after 4 s
 */
import type {
  Backend,
  EventMap,
  EventName,
  FeedAlbum,
  IpcError,
  Library,
  PlayerSnapshot,
  PlayerStatus,
  PlaylistKind,
  RepeatMode,
  Track,
  Unlisten,
} from './ipc';
import {
  EMPTY_LIBRARY,
  addToPlaylist,
  clearRecent,
  createPlaylist,
  deletePlaylist,
  moveInPlaylist,
  recordPlay,
  removeFromPlaylist,
  renamePlaylist,
  sanitizeLibrary,
  setLiked,
} from './library-ops';

type Handler<K extends EventName> = (payload: EventMap[K]) => void;

const SONGS: Array<[title: string, artists: string, secs: number]> = [
  ['Low Orbit', 'Mara Vell', 214],
  ['Paper Lanterns', 'The Quiet Hours', 187],
  ['Saltwater Radio', 'Juno Park, Ellis Crane', 241],
  ['Velvet Static', 'Neon Harbor', 198],
  ['Midnight Ferry', 'Odessa Lane', 263],
  ['Glasshouse', 'Kite & Compass', 176],
  ['Slow Burn Summer', 'Rivers Ahead', 229],
  ['Northern Lights Again', 'Mara Vell, Theo Ash', 252],
  ['Counting Satellites', 'Little Atlas', 205],
  ['Copper Moon', 'Odessa Lane', 193],
];

const CHANNELS = ['Mara Vell - Topic', 'Late Night Lyrics', 'Vinyl Archive HD', 'IndieSound Official', 'chill beats 24/7'];
const YT_SUFFIXES = [
  '(Official Audio)',
  '[Official Lyric Video] | 4K Remastered',
  '- Live at the Old Theatre (Full Performance, HD)',
  '(slowed + reverb) | 1 hour loop for studying and relaxing',
  'Visualizer',
  '& Friends: The Complete Northern Sessions, Recorded Live in One Take at the Old Lighthouse',
];

function hash(text: string): number {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

/** Generates original cover art as an inline SVG data URI (no network assets). */
function coverFor(seed: string): string {
  const h = hash(seed);
  const hue = h % 360;
  const hue2 = (hue + 40 + ((h >> 8) % 120)) % 360;
  const shape = (h >> 4) % 3;
  const art =
    shape === 0
      ? `<circle cx="150" cy="150" r="${70 + (h % 40)}" fill="hsl(${hue2} 70% 62%)" opacity=".85"/>`
      : shape === 1
        ? `<rect x="60" y="60" width="180" height="180" transform="rotate(${h % 90} 150 150)" fill="hsl(${hue2} 65% 58%)" opacity=".8"/>`
        : `<path d="M0 ${200 - (h % 60)} Q150 ${60 + (h % 80)} 300 ${180 + (h % 50)} V300 H0Z" fill="hsl(${hue2} 70% 55%)" opacity=".85"/>`;
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300" viewBox="0 0 300 300">` +
    `<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">` +
    `<stop offset="0" stop-color="hsl(${hue} 55% 30%)"/><stop offset="1" stop-color="hsl(${hue} 60% 12%)"/>` +
    `</linearGradient></defs><rect width="300" height="300" fill="url(#g)"/>${art}` +
    `<circle cx="150" cy="150" r="40" fill="none" stroke="hsl(${hue} 30% 92%)" stroke-opacity=".35" stroke-width="2"/></svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

function titleCase(text: string): string {
  return text.replace(/\b\p{L}/gu, (c) => c.toUpperCase());
}

function buildResults(query: string, idPrefix = ''): Track[] {
  const q = query.trim().toLowerCase();
  const matches = SONGS.filter(([t, a]) => t.toLowerCase().includes(q) || a.toLowerCase().includes(q));
  // Matches first, then the rest of the catalogue so results don't repeat.
  const pool = matches.length > 0 ? [...matches, ...SONGS.filter((s) => !matches.includes(s))] : SONGS;
  const seed = hash(q);
  const songCount = 5 + (seed % 4);
  const songs: Track[] = [];
  for (let i = 0; i < songCount; i++) {
    const [title, artists, secs] = pool[(matches.length > 0 ? i : seed + i) % pool.length]!;
    const display = matches.length > 0 || i > 0 ? title : titleCase(q) || title;
    const id = `${idPrefix}song-${hash(display + artists + i).toString(36)}`;
    songs.push({
      id,
      title: display,
      artists,
      duration_secs: secs + ((seed >> i) % 20),
      // Leave one cover empty so the fallback label gets exercised.
      cover_url: i === 2 ? null : coverFor(id),
      from_youtube: false,
    });
  }
  const videos: Track[] = [];
  for (let i = 0; i < 4; i++) {
    const base = songs[i % songs.length]!;
    const id = `${idPrefix}yt-${hash(base.id + i).toString(36)}`;
    videos.push({
      id,
      title: `${base.artists.split(',')[0]} - ${base.title} ${YT_SUFFIXES[(seed + i) % YT_SUFFIXES.length]}`,
      artists: CHANNELS[(seed + i) % CHANNELS.length]!,
      duration_secs: i === 3 ? null : (base.duration_secs ?? 200) + 7 * i,
      cover_url: coverFor(id),
      from_youtube: true,
    });
  }
  return [...songs, ...videos];
}

const delay = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

// ---- Home feed fake data (deterministic: same args -> same result) ----

const ALBUMS: Array<[title: string, artist: string, year: number]> = [
  ['Harbor Lights', 'Neon Harbor', 2026],
  ['Quiet Hours, Vol. 2', 'The Quiet Hours', 2026],
  ['Atlas', 'Little Atlas', 2026],
  ['Ferry Tales', 'Odessa Lane', 2025],
  ['Compass Rose', 'Kite & Compass', 2026],
  ['Long Way North', 'Mara Vell, Theo Ash', 2026],
  ['Rivers Ahead (Deluxe)', 'Rivers Ahead', 2025],
  ['Saltwater EP', 'Juno Park', 2026],
];

/** A song from the fake catalogue, with a stable id derived from `seed`. */
function feedSong(seed: string, index: number, artistOverride?: string): Track {
  const h = hash(seed + index);
  const [title, artists, secs] = SONGS[h % SONGS.length]!;
  const id = `feed-${h.toString(36)}`;
  return {
    id,
    title: index < SONGS.length ? title : `${title} (${['Remix', 'Live', 'Acoustic', 'Reprise'][h % 4]})`,
    artists: artistOverride ?? artists,
    duration_secs: secs + (h % 30),
    cover_url: coverFor(id),
    from_youtube: false,
  };
}

function feedChartsMock(country: string): Track[] {
  const out: Track[] = [];
  for (let i = 0; i < 20; i++) out.push(feedSong(`chart-${country}`, i));
  return out;
}

function feedNewReleasesMock(): FeedAlbum[] {
  return ALBUMS.map(([title, artist, year]) => {
    const id = `MPREb_mock${hash(title).toString(36)}`;
    return { id, title, artist, cover_url: coverFor(id), year };
  });
}

function feedRadioMock(trackId: string): Track[] {
  const seen = new Set<string>([trackId]);
  const out: Track[] = [];
  for (let i = 0; out.length < 25 && i < 60; i++) {
    const t = feedSong(`radio-${trackId}`, i);
    if (seen.has(t.id)) continue;
    seen.add(t.id);
    out.push(t);
  }
  return out;
}

function feedAlbumMock(albumId: string): Track[] {
  const album = ALBUMS.find(([title]) => `MPREb_mock${hash(title).toString(36)}` === albumId);
  const count = 6 + (hash(albumId) % 7);
  const out: Track[] = [];
  for (let i = 0; i < count; i++) {
    const t = feedSong(`album-${albumId}`, i, album?.[1]);
    // Album tracks share the album cover.
    out.push({ ...t, cover_url: coverFor(albumId) });
  }
  return out;
}

/** Magic ids for testing states: an id/country containing "!offline" rejects like a dead network. */
function feedFailure(arg: string | undefined): void {
  if (arg && arg.toLowerCase().includes('!offline')) {
    const error: IpcError = { kind: 'network', message: 'YouTube Music feed: error sending request: connection timed out' };
    throw error;
  }
}

// Original placeholder lyrics for the mock (written for this app).
const VERSES: string[][] = [
  [
    'Streetlights hum a song I almost know',
    'Every window glowing soft and slow',
    'I keep your voice inside the radio',
    '(radio, radio)',
    'Turn it up and let the static go',
  ],
  [
    'We were paper boats on summer rain',
    'Drifting past the edges of the frame',
    'Counting every star that knows your name',
    '(knows your name)',
    'Nothing here will ever feel the same',
  ],
  [
    'So hold the needle where the groove begins',
    'Spin me back to where the night still spins',
    'Low and steady, let the chorus in',
    'Low and steady, let the chorus in',
  ],
];

const pad = (n: number) => String(Math.floor(n)).padStart(2, '0');
const stamp = (t: number) => `${pad(t / 60)}:${pad(t % 60)}.${pad((t % 1) * 100)}`;

/** Builds LRC for a track: an intro, verses, an instrumental break, then the chorus twice. */
function mockLrc(track: Track, wordSynced: boolean): string {
  const duration = track.duration_secs ?? 180;
  const seed = hash(track.id);
  const sections = [VERSES[seed % 2]!, VERSES[2]!, VERSES[(seed + 1) % 2]!, VERSES[2]!];
  const out: string[] = [`[ti:${track.title}]`, `[ar:${track.artists}]`];
  let t = 6 + (seed % 5);
  sections.forEach((section, si) => {
    for (const line of section) {
      const words = line.split(' ');
      const lineSecs = Math.max(2.2, words.length * 0.45);
      if (wordSynced) {
        let wt = t;
        const per = (lineSecs - 0.4) / words.length;
        const body = words.map((w, i) => `<${stamp(wt + i * per)}>${w}${i < words.length - 1 ? ' ' : ''}`).join('');
        wt += words.length * per;
        out.push(`[${stamp(t)}]${body}<${stamp(wt)}>`);
      } else {
        out.push(`[${stamp(t)}]${line}`);
      }
      t += lineSecs + 0.9;
    }
    // A guitar break after the first chorus.
    t += si === 1 ? 14 : 2.5;
    if (si === 1) out.push(`[${stamp(t - 14)}]`);
  });
  if (t < duration - 4) out.push(`[${stamp(t + 1)}]${wordSynced ? '<' + stamp(t + 1) + '>Low and <' + stamp(t + 2) + '>steady<' + stamp(t + 4) + '>' : 'Low and steady'}`);
  return out.join('\n');
}

export function createMockBackend(): Backend {
  const handlers = new Map<EventName, Set<Handler<EventName>>>();

  let status: PlayerStatus = 'idle';
  let track: Track | null = null;
  let duration = 0;
  let positionBase = 0; // seconds at `positionAt`
  let positionAt = 0; // performance.now() when positionBase was taken
  let volume = 0.8;
  const queue: Track[] = [];
  const history: Track[] = [];
  let repeat: RepeatMode = 'off';
  let loadToken = 0;
  let positionTimer: ReturnType<typeof setTimeout> | undefined;
  let levelTimer: ReturnType<typeof setInterval> | undefined;

  // ---- library (mirrors src-tauri/src/library.rs through library-ops) ----
  const LIBRARY_KEY = 'groove.mock.library';
  let library: Library = loadMockLibrary();
  let playlistSeq = 0;

  function loadMockLibrary(): Library {
    try {
      const raw = localStorage.getItem(LIBRARY_KEY);
      if (raw) return sanitizeLibrary(JSON.parse(raw));
    } catch {
      /* storage unavailable or corrupt: start empty */
    }
    return EMPTY_LIBRARY;
  }

  /** Applies a library change, persists it, emits `library://changed`, returns a copy. */
  async function mutateLibrary(fn: (lib: Library) => Library): Promise<Library> {
    await delay(20);
    try {
      library = fn(library);
    } catch (error) {
      const err: IpcError = { kind: 'other', message: error instanceof Error ? error.message : String(error) };
      throw err;
    }
    try {
      localStorage.setItem(LIBRARY_KEY, JSON.stringify(library));
    } catch {
      /* ignore */
    }
    const copy = structuredClone(library);
    emit('library://changed', structuredClone(library));
    return copy;
  }

  function emit<K extends EventName>(event: K, payload: EventMap[K]) {
    const set = handlers.get(event);
    if (!set) return;
    for (const handler of set) (handler as Handler<K>)(payload);
  }

  function currentPosition(): number {
    if (status !== 'playing') return positionBase;
    return Math.min(duration, positionBase + (performance.now() - positionAt) / 1000);
  }

  function setState(next: PlayerStatus, message?: string) {
    status = next;
    emit('player://state', { status, track, message: message ?? null });
  }

  function emitPosition() {
    emit('player://position', { position_secs: currentPosition(), duration_secs: duration });
  }

  const MAX_HISTORY = 50;
  function pushHistory(t: Track) {
    history.push(t);
    if (history.length > MAX_HISTORY) history.splice(0, history.length - MAX_HISTORY);
  }

  /** Emitted after EVERY queue/history change so the UI never has to guess. */
  function emitQueue() {
    emit('player://queue', { upcoming: [...queue], history: [...history] });
  }

  function stopTimers() {
    clearTimeout(positionTimer);
    clearInterval(levelTimer);
    positionTimer = undefined;
    levelTimer = undefined;
  }

  function startTimers() {
    stopTimers();
    const tickPosition = () => {
      if (status !== 'playing') return;
      const pos = currentPosition();
      emitPosition();
      if (pos >= duration) {
        void advance(true);
        return;
      }
      // ~20 Hz with jitter, like a real event loop under load.
      positionTimer = setTimeout(tickPosition, 35 + Math.random() * 30);
    };
    tickPosition();

    const start = performance.now();
    levelTimer = setInterval(() => {
      if (status !== 'playing') return;
      const t = (performance.now() - start) / 1000;
      const beat = Math.pow(Math.max(0, Math.cos(t * Math.PI * 2 * (118 / 60))), 6); // kick at 118 bpm
      const phrase = 0.55 + 0.45 * Math.sin(t * 0.35);
      const level = Math.min(1, (0.18 + 0.55 * beat + 0.25 * Math.random()) * phrase * (0.4 + volume * 0.6));
      emit('player://level', { level });
    }, 33);
  }

  async function load(next: Track) {
    const token = ++loadToken;
    stopTimers();
    if (track && track.id !== next.id) {
      pushHistory(track);
      emitQueue();
    }
    track = next;
    duration = next.duration_secs ?? 180;
    positionBase = 0;
    positionAt = performance.now();
    setState('loading');
    emit('player://level', { level: 0 });
    emitPosition();

    // Stream URL lookup takes a while with yt-dlp.
    await delay(700 + Math.random() * 600);
    if (token !== loadToken) return;

    if (next.id.startsWith('botplay-')) {
      const message =
        "yt-dlp failed during stream URL lookup: ERROR: [youtube] Sign in to confirm you're not a bot.";
      emit('player://error', { kind: 'bot_check', message });
      setState('error', message);
      return;
    }

    positionBase = 0;
    positionAt = performance.now();
    setState('playing');
    startTimers();
    void mutateLibrary((lib) => recordPlay(lib, next, Date.now()));
  }

  async function advance(auto: boolean) {
    // Repeat only applies when a track reaches its end (auto), not on a manual next().
    if (auto && track) {
      if (repeat === 'one') {
        await load(track);
        return;
      }
      if (repeat === 'all') {
        if (queue.length === 0) {
          // Nothing else queued: replay the finished track.
          await load(track);
          return;
        }
        // Send the finished track to the back of the queue, then advance.
        const finished = track;
        const next = queue.shift()!;
        queue.push(finished);
        // load() pushes the *previous* track to history; suppress that here because the
        // finished track is going back into the queue, not into history.
        track = null;
        await load(next);
        emitQueue();
        return;
      }
    }
    const next = queue.shift();
    if (next) {
      await load(next);
      emitQueue();
    } else if (auto) {
      stopTimers();
      positionBase = duration;
      setState('idle');
      emitPosition();
      emit('player://level', { level: 0 });
    }
  }

  return {
    kind: 'mock',

    async search(query: string): Promise<Track[]> {
      const q = query.trim();
      const lower = q.toLowerCase();
      await delay(lower.includes('!slow') ? 4000 : 450 + Math.random() * 500);
      if (lower.includes('!offline')) {
        const error: IpcError = {
          kind: 'network',
          message: 'YouTube Music search: error sending request: connection timed out',
        };
        throw error;
      }
      if (lower.includes('!bot')) {
        if (lower.includes('!botplay')) return buildResults(q.replace(/!botplay/i, ''), 'botplay-');
        const error: IpcError = {
          kind: 'bot_check',
          message: "YouTube search: Sign in to confirm you're not a bot",
        };
        throw error;
      }
      if (lower.includes('!empty')) return [];
      return buildResults(q.replace(/!\w+/g, '').trim() || 'low orbit');
    },

    async play(next: Track) {
      void load(next);
    },

    async pause() {
      if (status !== 'playing') return;
      positionBase = currentPosition();
      positionAt = performance.now();
      stopTimers();
      setState('paused');
      emitPosition();
      emit('player://level', { level: 0 });
    },

    async resume() {
      if (status !== 'paused') return;
      positionAt = performance.now();
      setState('playing');
      startTimers();
    },

    async seek(secs: number) {
      if (!track) return;
      positionBase = Math.max(0, Math.min(duration, secs));
      positionAt = performance.now();
      // Real seeks take a moment before the decoder reports the new position.
      await delay(60);
      emitPosition();
    },

    async set_volume(v: number) {
      volume = Math.max(0, Math.min(1, v));
    },

    async next() {
      await advance(false);
    },

    async previous() {
      if (currentPosition() > 3 || history.length === 0) {
        if (track) {
          positionBase = 0;
          positionAt = performance.now();
          emitPosition();
        }
        return;
      }
      const prev = history.pop()!;
      if (track) queue.unshift(track);
      track = null; // so load() does not push the current track onto history again
      await load(prev);
      emitQueue();
    },

    async enqueue(next: Track) {
      queue.push(next);
      emitQueue();
      if (status === 'idle' && !track) await advance(false);
    },

    async set_queue(tracks: Track[]) {
      queue.splice(0, queue.length, ...tracks);
      emitQueue();
    },

    async set_repeat(mode: RepeatMode) {
      repeat = mode;
    },

    async get_state(): Promise<PlayerSnapshot> {
      return {
        status,
        track,
        message: null,
        position_secs: currentPosition(),
        duration_secs: duration,
        upcoming: [...queue],
        history: [...history],
        repeat,
      };
    },

    async library_get() {
      return structuredClone(library);
    },

    library_set_liked: (t: Track, liked: boolean) => mutateLibrary((lib) => setLiked(lib, t, liked, Date.now())),

    playlist_create: (name: string, tracks: Track[], kind: PlaylistKind = 'user') =>
      mutateLibrary((lib) =>
        createPlaylist(lib, `pl-${Date.now().toString(36)}-${++playlistSeq}`, name, tracks, Date.now(), kind),
      ),

    playlist_rename: (id: string, name: string) => mutateLibrary((lib) => renamePlaylist(lib, id, name, Date.now())),

    playlist_delete: (id: string) => mutateLibrary((lib) => deletePlaylist(lib, id)),

    playlist_add: (id: string, t: Track) => mutateLibrary((lib) => addToPlaylist(lib, id, t, Date.now())),

    playlist_remove: (id: string, trackId: string) =>
      mutateLibrary((lib) => removeFromPlaylist(lib, id, trackId, Date.now())),

    playlist_move: (id: string, trackId: string, to: number) =>
      mutateLibrary((lib) => moveInPlaylist(lib, id, trackId, to, Date.now())),

    recent_clear: () => mutateLibrary(clearRecent),

    async open_external(url: string) {
      if (typeof window !== 'undefined') window.open(url, '_blank', 'noopener,noreferrer');
    },

    async feedCharts(country?: string) {
      await delay(300);
      feedFailure(country);
      return feedChartsMock((country ?? 'US').toUpperCase());
    },

    async feedNewReleases() {
      await delay(300);
      return feedNewReleasesMock();
    },

    async feedRadio(trackId: string) {
      await delay(350);
      feedFailure(trackId);
      return feedRadioMock(trackId);
    },

    async feedAlbum(albumId: string) {
      await delay(250);
      feedFailure(albumId);
      return feedAlbumMock(albumId);
    },

    async get_lyrics(t: Track) {
      await delay(250 + Math.random() * 400);
      const h = hash(t.id);
      // Mix of cases: word-synced songs, line-synced songs, plain text, and no lyrics.
      if (t.from_youtube) {
        if (h % 3 === 0) return null;
        return { plain: VERSES.flat().join('\n'), source: 'YouTube Music (mock)' };
      }
      if (h % 7 === 0) return null;
      return { synced_lrc: mockLrc(t, h % 3 !== 0), source: 'LRCLIB (mock)' };
    },

    async listen<K extends EventName>(event: K, handler: Handler<K>): Promise<Unlisten> {
      let set = handlers.get(event);
      if (!set) {
        set = new Set();
        handlers.set(event, set);
      }
      set.add(handler as Handler<EventName>);
      return () => set.delete(handler as Handler<EventName>);
    },
  };
}
