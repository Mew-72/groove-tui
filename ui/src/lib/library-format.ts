/**
 * Pure time formatting for the Library Recent section: a compact "time ago" label and the
 * Today / Yesterday / This week / Earlier grouping. Kept dependency-free and side-effect-free
 * so it is unit-testable; the `now` argument is always passed in (never read from the clock).
 */

export type RecentGroup = 'today' | 'yesterday' | 'week' | 'earlier';

export const RECENT_GROUP_ORDER: RecentGroup[] = ['today', 'yesterday', 'week', 'earlier'];

export const RECENT_GROUP_LABELS: Record<RecentGroup, string> = {
  today: 'Today',
  yesterday: 'Yesterday',
  week: 'This week',
  earlier: 'Earlier',
};

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** Midnight (local) of the day that contains `ts`. */
function startOfDay(ts: number): number {
  const d = new Date(ts);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** Whole local-calendar days between the day of `then` and the day of `now` (now newer => >= 0). */
export function calendarDaysAgo(then: number, now: number): number {
  return Math.round((startOfDay(now) - startOfDay(then)) / DAY);
}

/**
 * Short relative label, e.g. "Just now", "5m ago", "3h ago", "Yesterday", "4d ago",
 * then an absolute date for anything older than a week. A future or invalid stamp reads "Just now".
 */
export function timeAgo(then: number, now: number): string {
  if (!Number.isFinite(then)) return 'Just now';
  const diff = now - then;
  if (diff < MINUTE) return 'Just now';
  if (diff < HOUR) {
    const m = Math.floor(diff / MINUTE);
    return `${m}m ago`;
  }
  const days = calendarDaysAgo(then, now);
  if (days <= 0) {
    const h = Math.floor(diff / HOUR);
    return `${h}h ago`;
  }
  if (days === 1) return 'Yesterday';
  if (days < 7) return `${days}d ago`;
  const d = new Date(then);
  const sameYear = new Date(now).getFullYear() === d.getFullYear();
  return d.toLocaleDateString(undefined, {
    month: 'short',
    day: 'numeric',
    ...(sameYear ? {} : { year: 'numeric' }),
  });
}

/** Which Recent group a timestamp falls into, relative to `now`. */
export function recentGroup(then: number, now: number): RecentGroup {
  const days = calendarDaysAgo(then, now);
  if (days <= 0) return 'today';
  if (days === 1) return 'yesterday';
  if (days < 7) return 'week';
  return 'earlier';
}

/**
 * Splits newest-first entries into ordered, non-empty groups. Input order is preserved inside
 * each group. `at(entry)` reads the entry's unix-ms timestamp.
 */
export function groupByRecency<T>(
  entries: readonly T[],
  at: (entry: T) => number,
  now: number,
): Array<{ group: RecentGroup; label: string; items: T[] }> {
  const buckets = new Map<RecentGroup, T[]>();
  for (const entry of entries) {
    const g = recentGroup(at(entry), now);
    const list = buckets.get(g);
    if (list) list.push(entry);
    else buckets.set(g, [entry]);
  }
  return RECENT_GROUP_ORDER.filter((g) => buckets.has(g)).map((group) => ({
    group,
    label: RECENT_GROUP_LABELS[group],
    items: buckets.get(group)!,
  }));
}
