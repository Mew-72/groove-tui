import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createMockBackend } from './ipc.mock';
import type { Backend, QueueEvent, RepeatMode, Track } from './ipc';

/**
 * Exercises the mock backend (contract v2 reference): the player://queue event fires on every
 * queue/history change, set_queue/set_repeat/get_state behave, and the end-of-track repeat
 * state machine matches CONTRACT_V2.md.
 */

function song(id: string, secs = 10): Track {
  return { id, title: id, artists: 'Artist', duration_secs: secs, cover_url: null, from_youtube: false };
}

/** Collector for a given event. */
function collect<K extends 'player://queue' | 'player://state'>(backend: Backend, event: K) {
  const events: unknown[] = [];
  void backend.listen(event, (e) => events.push(e));
  return events;
}

/** Runs pending timers until a predicate holds or a safety bound is hit (fake timers). */
async function runUntil(predicate: () => boolean, maxTicks = 20000): Promise<void> {
  for (let i = 0; i < maxTicks; i++) {
    if (predicate()) return;
    await vi.advanceTimersByTimeAsync(20);
  }
  throw new Error('runUntil: predicate never became true');
}

let nowMs = 0;

beforeEach(() => {
  vi.useFakeTimers();
  // Deterministic clocks so load/advance timing is reproducible.
  nowMs = 0;
  vi.spyOn(performance, 'now').mockImplementation(() => nowMs);
  vi.spyOn(Math, 'random').mockReturnValue(0);
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

/** Advance fake timers AND the performance clock together so position progresses. */
async function tick(ms: number) {
  const step = 20;
  for (let elapsed = 0; elapsed < ms; elapsed += step) {
    nowMs += step;
    await vi.advanceTimersByTimeAsync(step);
  }
}

async function playTrack(backend: Backend, track: Track, state: { status: string }) {
  await backend.play(track);
  await runUntil(() => state.status === 'playing');
}

describe('mock contract v2: set_queue / get_state / set_repeat', () => {
  it('set_queue replaces the upcoming queue and emits player://queue', async () => {
    const backend = createMockBackend();
    const queueEvents = collect(backend, 'player://queue') as QueueEvent[];
    await backend.set_queue([song('a'), song('b')]);
    expect(queueEvents.at(-1)?.upcoming.map((t) => t.id)).toEqual(['a', 'b']);
    await backend.set_queue([song('c')]);
    expect(queueEvents.at(-1)?.upcoming.map((t) => t.id)).toEqual(['c']);
  });

  it('get_state reflects queue and repeat', async () => {
    const backend = createMockBackend();
    await backend.set_queue([song('a'), song('b')]);
    await backend.set_repeat('all');
    const snap = await backend.get_state();
    expect(snap.upcoming.map((t) => t.id)).toEqual(['a', 'b']);
    expect(snap.repeat).toBe('all');
    expect(snap.status).toBe('idle');
  });
});

describe('mock contract v2: queue events through transport', () => {
  it('enqueue appends and emits', async () => {
    const backend = createMockBackend();
    const queueEvents = collect(backend, 'player://queue') as QueueEvent[];
    // enqueue on an idle player kicks off a load (real delay); the queue event fires first.
    const done = backend.enqueue(song('x', 10));
    expect(queueEvents.at(-1)?.upcoming.map((t) => t.id)).toContain('x');
    await tick(2000); // let the internal load() delay resolve so the promise settles
    await done;
  });

  it('play moves the previous track into history', async () => {
    const backend = createMockBackend();
    const state = { status: 'idle' };
    void backend.listen('player://state', (e) => (state.status = e.status));
    const queueEvents = collect(backend, 'player://queue') as QueueEvent[];

    await playTrack(backend, song('first'), state);
    await playTrack(backend, song('second'), state);

    expect(queueEvents.at(-1)?.history.map((t) => t.id)).toEqual(['first']);
  });
});

describe('mock contract v2: end-of-track repeat state machine', () => {
  async function playThenEnd(repeat: RepeatMode, queue: Track[]) {
    const backend = createMockBackend();
    const state = { status: 'idle', trackId: null as string | null };
    void backend.listen('player://state', (e) => {
      state.status = e.status;
      state.trackId = e.track?.id ?? state.trackId;
    });
    const queueEvents = collect(backend, 'player://queue') as QueueEvent[];

    await backend.set_repeat(repeat);
    if (queue.length) await backend.set_queue(queue);

    await backend.play(song('cur', 10));
    await runUntil(() => state.status === 'playing');

    // Let the track reach its end (10 s) so the position timer calls advance(true).
    await tick(11000);
    return { backend, state, queueEvents };
  }

  it("'one' replays the current track", async () => {
    const { state } = await playThenEnd('one', []);
    await runUntil(() => state.status === 'playing');
    expect(state.trackId).toBe('cur');
  });

  it("'all' with an empty queue replays the current track", async () => {
    const { state } = await playThenEnd('all', []);
    await runUntil(() => state.status === 'playing');
    expect(state.trackId).toBe('cur');
  });

  it("'all' advances and sends the finished track to the back of the queue", async () => {
    const { state, queueEvents } = await playThenEnd('all', [song('next', 10)]);
    await runUntil(() => state.trackId === 'next');
    expect(state.trackId).toBe('next');
    // The finished 'cur' track is now at the back of the upcoming queue.
    expect(queueEvents.at(-1)?.upcoming.map((t) => t.id)).toEqual(['cur']);
  });

  it("'off' with an empty queue goes idle at the end", async () => {
    const { state } = await playThenEnd('off', []);
    await runUntil(() => state.status === 'idle');
    expect(state.status).toBe('idle');
  });

  it("'off' advances to the next queued track", async () => {
    const { state } = await playThenEnd('off', [song('next', 10)]);
    await runUntil(() => state.trackId === 'next');
    expect(state.trackId).toBe('next');
  });
});

describe('mock home feed (contract v5)', () => {
  async function settle<T>(p: Promise<T>): Promise<T> {
    await vi.advanceTimersByTimeAsync(1000);
    return p;
  }

  it('is deterministic and returns covers', async () => {
    const backend = createMockBackend();
    const a = await settle(backend.feedCharts('us'));
    const b = await settle(backend.feedCharts('US'));
    expect(a.length).toBe(20);
    expect(a).toEqual(b);
    expect(a.every((t) => !!t.cover_url && !t.from_youtube)).toBe(true);
    const albums = await settle(backend.feedNewReleases());
    expect(albums.length).toBeGreaterThan(0);
    expect(albums.every((x) => !!x.cover_url && x.id.length > 0)).toBe(true);
    const tracks = await settle(backend.feedAlbum(albums[0]!.id));
    expect(tracks.length).toBeGreaterThan(0);
    expect(tracks.every((t) => t.artists === albums[0]!.artist)).toBe(true);
  });

  it('radio drops the seed, dedupes and caps at 25', async () => {
    const backend = createMockBackend();
    const charts = await settle(backend.feedCharts());
    const seed = charts[0]!.id;
    const radio = await settle(backend.feedRadio(seed));
    expect(radio.length).toBeLessThanOrEqual(25);
    expect(radio.some((t) => t.id === seed)).toBe(false);
    expect(new Set(radio.map((t) => t.id)).size).toBe(radio.length);
  });

  it('"!offline" rejects with a network IpcError', async () => {
    const backend = createMockBackend();
    const p = backend.feedRadio('!offline').catch((e: unknown) => e);
    await vi.advanceTimersByTimeAsync(1000);
    expect(await p).toMatchObject({ kind: 'network' });
  });
});
