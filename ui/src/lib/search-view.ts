/**
 * Pure view logic for the Home search results: which rows each section shows, how many are
 * folded away, and the labels that describe them. Kept out of the components so it is testable.
 */

export interface SectionInput<T> {
  songs: T[];
  videos: T[];
  showSongs: boolean;
  showVideos: boolean;
  expanded: boolean;
  /** Rows per section while collapsed. */
  collapsed: number;
}

export interface SectionView<T> {
  songs: T[];
  videos: T[];
  /** Rows hidden by the collapsed view (sections that are switched off do not count). */
  hidden: number;
}

export function sliceSections<T>(input: SectionInput<T>): SectionView<T> {
  const cap = (list: T[], on: boolean) => (!on ? [] : input.expanded ? list : list.slice(0, input.collapsed));
  const songs = cap(input.songs, input.showSongs);
  const videos = cap(input.videos, input.showVideos);
  const overflow = (list: T[], on: boolean) => (on ? Math.max(0, list.length - input.collapsed) : 0);
  const hidden = input.expanded ? 0 : overflow(input.songs, input.showSongs) + overflow(input.videos, input.showVideos);
  return { songs, videos, hidden };
}

/** Label for the expand/collapse pill. Says what it does instead of a bare "More". */
export function expandLabel(expanded: boolean, hidden: number): string {
  if (expanded) return 'Show fewer results';
  return hidden > 0 ? `Show all results (+${hidden})` : 'Show all results';
}

export type ResultKind = 'song' | 'video';

export function resultKind(track: { from_youtube: boolean }): ResultKind {
  return track.from_youtube ? 'video' : 'song';
}

export const KIND_LABEL: Record<ResultKind, string> = { song: 'Song', video: 'Video' };

/** "1 song" / "3 videos". */
export function countLabel(n: number, kind: ResultKind): string {
  return `${n} ${kind}${n === 1 ? '' : 's'}`;
}
