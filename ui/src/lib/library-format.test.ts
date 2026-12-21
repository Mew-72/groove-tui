import { describe, expect, it } from 'vitest';
import {
  calendarDaysAgo,
  groupByRecency,
  recentGroup,
  RECENT_GROUP_ORDER,
  timeAgo,
} from './library-format';

// A fixed "now": Fri 2026-10-30 15:00 local.
const NOW = new Date(2026, 9, 30, 15, 0, 0).getTime();
const MIN = 60_000;
const HOUR = 60 * MIN;

function at(h: number): number {
  // h hours before NOW.
  return NOW - h * HOUR;
}

describe('timeAgo', () => {
  it('reads "Just now" under a minute and for future/invalid stamps', () => {
    expect(timeAgo(NOW - 30_000, NOW)).toBe('Just now');
    expect(timeAgo(NOW + HOUR, NOW)).toBe('Just now');
    expect(timeAgo(Number.NaN, NOW)).toBe('Just now');
  });

  it('counts minutes then hours within the same day', () => {
    expect(timeAgo(NOW - 5 * MIN, NOW)).toBe('5m ago');
    expect(timeAgo(NOW - 3 * HOUR, NOW)).toBe('3h ago');
  });

  it('switches to Yesterday and day counts across calendar days', () => {
    // 09:00 the previous calendar day is "Yesterday", not "30h ago".
    expect(timeAgo(new Date(2026, 9, 29, 9, 0, 0).getTime(), NOW)).toBe('Yesterday');
    expect(timeAgo(new Date(2026, 9, 27, 9, 0, 0).getTime(), NOW)).toBe('3d ago');
  });

  it('shows an absolute date past a week', () => {
    const label = timeAgo(new Date(2026, 9, 1, 9, 0, 0).getTime(), NOW);
    expect(label).toMatch(/Oct/);
    expect(label).not.toMatch(/ago/);
  });
});

describe('calendarDaysAgo', () => {
  it('is 0 for any time earlier the same day', () => {
    expect(calendarDaysAgo(new Date(2026, 9, 30, 1, 0, 0).getTime(), NOW)).toBe(0);
  });
  it('counts whole calendar days regardless of clock time', () => {
    // late last night -> early this morning is still 1 day.
    expect(calendarDaysAgo(new Date(2026, 9, 29, 23, 30, 0).getTime(), NOW)).toBe(1);
  });
});

describe('recentGroup', () => {
  it('buckets by calendar distance', () => {
    expect(recentGroup(at(1), NOW)).toBe('today');
    expect(recentGroup(new Date(2026, 9, 29, 10, 0, 0).getTime(), NOW)).toBe('yesterday');
    expect(recentGroup(new Date(2026, 9, 26, 10, 0, 0).getTime(), NOW)).toBe('week');
    expect(recentGroup(new Date(2026, 9, 1, 10, 0, 0).getTime(), NOW)).toBe('earlier');
  });
});

describe('groupByRecency', () => {
  const entry = (ms: number) => ({ played_at: ms });

  it('returns only non-empty groups in fixed order, preserving input order', () => {
    const entries = [
      entry(at(1)), // today
      entry(at(2)), // today
      entry(new Date(2026, 9, 1, 9, 0, 0).getTime()), // earlier
      entry(new Date(2026, 9, 29, 9, 0, 0).getTime()), // yesterday
    ];
    const groups = groupByRecency(entries, (e) => e.played_at, NOW);
    expect(groups.map((g) => g.group)).toEqual(['today', 'yesterday', 'earlier']);
    expect(groups[0]!.items).toHaveLength(2);
    expect(groups[0]!.items[0]!.played_at).toBe(at(1));
  });

  it('is empty for no entries', () => {
    expect(groupByRecency([], (e: { played_at: number }) => e.played_at, NOW)).toEqual([]);
  });

  it('never emits a group outside the canonical order', () => {
    const groups = groupByRecency([entry(at(1))], (e) => e.played_at, NOW);
    for (const g of groups) expect(RECENT_GROUP_ORDER).toContain(g.group);
  });
});
