import { describe, expect, it } from 'vitest';
import type { Track } from './ipc';
import {
  addToQueue,
  cycleRepeat,
  dropIndexAt,
  moveItem,
  mulberry32,
  playNext,
  queueDuration,
  queueKeys,
  removeAt,
  shuffle,
} from './queue-ops';

function t(id: string): Track {
  return { id, title: id, artists: 'a', from_youtube: false };
}
const ids = (arr: Track[]) => arr.map((x) => x.id);

describe('removeAt', () => {
  it('removes the item at the index', () => {
    expect(removeAt([1, 2, 3], 1)).toEqual([1, 3]);
  });
  it('is a no-op (but a copy) for out-of-range indices', () => {
    const src = [1, 2, 3];
    expect(removeAt(src, 9)).toEqual([1, 2, 3]);
    expect(removeAt(src, -1)).toEqual([1, 2, 3]);
    expect(removeAt(src, 9)).not.toBe(src);
  });
  it('does not mutate the input', () => {
    const src = [1, 2, 3];
    removeAt(src, 0);
    expect(src).toEqual([1, 2, 3]);
  });
});

describe('moveItem', () => {
  it('moves forward', () => {
    expect(moveItem([1, 2, 3, 4], 0, 2)).toEqual([2, 3, 1, 4]);
  });
  it('moves backward', () => {
    expect(moveItem([1, 2, 3, 4], 3, 1)).toEqual([1, 4, 2, 3]);
  });
  it('clamps out-of-range targets to the ends', () => {
    expect(moveItem([1, 2, 3], 0, 99)).toEqual([2, 3, 1]);
    expect(moveItem([1, 2, 3], 2, -5)).toEqual([3, 1, 2]);
  });
  it('is a no-op when from === to', () => {
    expect(moveItem([1, 2, 3], 1, 1)).toEqual([1, 2, 3]);
  });
  it('handles an empty array', () => {
    expect(moveItem([], 0, 1)).toEqual([]);
  });
  it('does not mutate the input', () => {
    const src = [1, 2, 3];
    moveItem(src, 0, 2);
    expect(src).toEqual([1, 2, 3]);
  });
});

describe('shuffle', () => {
  it('keeps the same multiset of items', () => {
    const src = [1, 2, 3, 4, 5, 6, 7, 8];
    const out = shuffle(src, mulberry32(42));
    expect([...out].sort((a, b) => a - b)).toEqual(src);
  });
  it('is deterministic for a fixed seed', () => {
    expect(shuffle([1, 2, 3, 4, 5], mulberry32(7))).toEqual(shuffle([1, 2, 3, 4, 5], mulberry32(7)));
  });
  it('actually reorders for a typical seed', () => {
    const src = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    expect(shuffle(src, mulberry32(123))).not.toEqual(src);
  });
  it('does not mutate the input and copies length-1/0 arrays', () => {
    const src = [1, 2, 3];
    const out = shuffle(src, mulberry32(1));
    expect(src).toEqual([1, 2, 3]);
    expect(out).not.toBe(src);
    expect(shuffle([], mulberry32(1))).toEqual([]);
    expect(shuffle([9], mulberry32(1))).toEqual([9]);
  });
});

describe('mulberry32', () => {
  it('yields values in [0, 1)', () => {
    const rng = mulberry32(999);
    for (let i = 0; i < 1000; i++) {
      const v = rng();
      expect(v).toBeGreaterThanOrEqual(0);
      expect(v).toBeLessThan(1);
    }
  });
});

describe('playNext / addToQueue', () => {
  it('playNext inserts at the front', () => {
    expect(ids(playNext([t('a'), t('b')], t('z')))).toEqual(['z', 'a', 'b']);
  });
  it('addToQueue appends at the end', () => {
    expect(ids(addToQueue([t('a'), t('b')], t('z')))).toEqual(['a', 'b', 'z']);
  });
  it('neither mutates the input', () => {
    const src = [t('a')];
    playNext(src, t('z'));
    addToQueue(src, t('z'));
    expect(ids(src)).toEqual(['a']);
  });
});

describe('playNext keeps the rest of the queue', () => {
  it('moves an already-queued track to the front instead of duplicating it', () => {
    expect(ids(playNext([t('a'), t('b'), t('c')], t('c')))).toEqual(['c', 'a', 'b']);
  });
  it('works on an empty queue', () => {
    expect(ids(playNext([], t('z')))).toEqual(['z']);
  });
});

describe('queueKeys', () => {
  it('numbers duplicates so keys stay unique', () => {
    expect(queueKeys([t('a'), t('b'), t('a')])).toEqual(['a#0', 'b#0', 'a#1']);
  });
  it('keys follow the track, not the position', () => {
    const before = queueKeys([t('a'), t('b'), t('c')]);
    const after = queueKeys(moveItem([t('a'), t('b'), t('c')], 0, 2));
    expect(after).toEqual([before[1], before[2], before[0]]);
  });
});

describe('dropIndexAt', () => {
  const rows = [
    { top: 0, bottom: 40 },
    { top: 42, bottom: 82 },
    { top: 84, bottom: 124 },
  ];
  it('finds the row under the pointer', () => {
    expect(dropIndexAt(rows, 10)).toBe(0);
    expect(dropIndexAt(rows, 60)).toBe(1);
    expect(dropIndexAt(rows, 100)).toBe(2);
  });
  it('maps the gap between rows to the row above', () => {
    expect(dropIndexAt(rows, 41)).toBe(0);
  });
  it('clamps above and below the list', () => {
    expect(dropIndexAt(rows, -50)).toBe(0);
    expect(dropIndexAt(rows, 999)).toBe(2);
  });
  it('returns -1 for no rows', () => {
    expect(dropIndexAt([], 5)).toBe(-1);
  });
});

describe('queueDuration', () => {
  it('sums known durations', () => {
    expect(queueDuration([{ duration_secs: 60 }, { duration_secs: null }, { duration_secs: 30.5 }])).toBe(90.5);
  });
});

describe('cycleRepeat', () => {
  it('cycles off -> all -> one -> off', () => {
    expect(cycleRepeat('off')).toBe('all');
    expect(cycleRepeat('all')).toBe('one');
    expect(cycleRepeat('one')).toBe('off');
  });
});
