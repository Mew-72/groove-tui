/**
 * Lyrics model and LRC parsing.
 *
 * The backend returns raw LRC (e.g. from LRCLIB) and/or plain text. Supported:
 *  - line-synced LRC:       [01:02.50]Some line
 *  - enhanced (word) LRC:   [01:02.50]<01:02.50>Some <01:02.90>line <01:03.40>
 *  - several stamps a line: [00:12.00][01:40.00]Chorus line
 *  - [offset:+250] in ms (positive = lyrics earlier, per the LRC convention)
 *  - empty stamped lines mark instrumental breaks
 *  - a line wrapped in parentheses is a background vocal
 */

export interface LyricWord {
  text: string;
  start: number;
  end: number;
}

export interface SyncedLine {
  start: number;
  end: number;
  text: string;
  /** Present for word-synced (karaoke) lyrics. */
  words?: LyricWord[];
  /** "(ooh, ooh)" style backing vocals: rendered smaller and quieter. */
  background: boolean;
}

/** A pause long enough to show the interlude dots. */
export interface Interlude {
  start: number;
  end: number;
}

export type LyricItem = ({ kind: 'line' } & SyncedLine) | ({ kind: 'gap' } & Interlude);

export type Lyrics =
  | { kind: 'synced'; items: LyricItem[]; wordSynced: boolean; source: string | null }
  | { kind: 'static'; lines: string[]; source: string | null };

/** Gaps at least this long (seconds) get interlude dots. */
export const INTERLUDE_MIN_SECS = 4.5;
/** How long a line is assumed to last when followed by a long gap. */
const SECS_PER_WORD = 0.42;

const STAMP = /\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\]/g;
const WORD_STAMP = /<(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?>/g;
const META = /^\[(ar|ti|al|au|by|length|re|ve|offset|#):?([^\]]*)\]\s*$/i;

function toSecs(min: string, sec: string, frac?: string): number {
  const f = frac ? Number(frac) / 10 ** frac.length : 0;
  return Number(min) * 60 + Number(sec) + f;
}

function clean(text: string): string {
  return text.replace(/\s+/g, ' ').trim();
}

function isBackground(text: string): boolean {
  return /^\(.*\)$/.test(text);
}

interface RawLine {
  start: number;
  text: string;
  words?: Array<{ text: string; start: number }>;
  wordEnd?: number;
}

/** Parse the words of an enhanced-LRC line body. */
function parseWords(body: string, offset: number): { words: Array<{ text: string; start: number }>; end?: number } | null {
  const marks = [...body.matchAll(WORD_STAMP)];
  if (marks.length === 0) return null;
  const words: Array<{ text: string; start: number }> = [];
  let end: number | undefined;
  marks.forEach((m, i) => {
    const start = toSecs(m[1]!, m[2]!, m[3]) - offset;
    const from = m.index! + m[0].length;
    const to = i + 1 < marks.length ? marks[i + 1]!.index! : body.length;
    const text = body.slice(from, to);
    if (text.trim() === '') {
      // A trailing stamp closes the last word.
      if (i === marks.length - 1) end = start;
      return;
    }
    words.push({ text, start });
  });
  return words.length > 0 ? { words, end } : null;
}

/** Parse LRC text. Returns null if it has no timestamps. */
export function parseLrc(lrc: string): { items: LyricItem[]; wordSynced: boolean } | null {
  let offset = 0;
  const raw: RawLine[] = [];

  for (const rawLine of lrc.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) continue;
    const meta = META.exec(line);
    if (meta) {
      if (meta[1]!.toLowerCase() === 'offset') offset = (Number(meta[2]) || 0) / 1000;
      continue;
    }
    const stamps = [...line.matchAll(STAMP)];
    if (stamps.length === 0 || stamps[0]!.index !== 0) continue;
    // Stamps must be contiguous at the start.
    let bodyStart = 0;
    const starts: number[] = [];
    for (const s of stamps) {
      if (s.index !== bodyStart) break;
      starts.push(toSecs(s[1]!, s[2]!, s[3]));
      bodyStart += s[0].length;
    }
    const body = line.slice(bodyStart);
    const parsedWords = parseWords(body, offset);
    const text = clean(body.replace(WORD_STAMP, ''));
    for (const s of starts) {
      // Word stamps belong to the first occurrence only; repeats are shifted copies.
      const shift = s - offset - (starts[0]! - offset);
      raw.push({
        start: Math.max(0, s - offset),
        text,
        words: parsedWords?.words.map((w) => ({ text: w.text, start: w.start + shift })),
        wordEnd: parsedWords?.end !== undefined ? parsedWords.end + shift : undefined,
      });
    }
  }

  if (raw.length === 0) return null;
  raw.sort((a, b) => a.start - b.start);

  const items: LyricItem[] = [];
  let wordSynced = false;
  let cursor = 0; // end of the previous sung line

  raw.forEach((r, i) => {
    const nextStart = raw[i + 1]?.start;
    if (r.text === '') {
      // Explicit instrumental break: the gap runs until the next line.
      return;
    }
    const wordCount = r.text.split(' ').length;
    const natural = Math.max(1.6, wordCount * SECS_PER_WORD + 0.6);
    let end = r.wordEnd ?? (nextStart !== undefined ? Math.min(nextStart, r.start + Math.max(natural, Math.min(nextStart - r.start, 7))) : r.start + natural);
    if (nextStart !== undefined) end = Math.min(end, nextStart);

    if (r.start - cursor >= INTERLUDE_MIN_SECS) {
      items.push({ kind: 'gap', start: cursor, end: r.start });
    }

    let words: LyricWord[] | undefined;
    if (r.words && r.words.length > 0) {
      wordSynced = true;
      words = r.words.map((w, wi) => ({
        text: w.text,
        start: w.start,
        end: Math.max(w.start, r.words![wi + 1]?.start ?? end),
      }));
    }
    items.push({ kind: 'line', start: r.start, end, text: r.text, words, background: isBackground(r.text) });
    cursor = end;
  });

  return items.some((i) => i.kind === 'line') ? { items, wordSynced } : null;
}

export interface LyricsPayloadLike {
  synced_lrc?: string | null;
  plain?: string | null;
  source?: string | null;
}

/** Turn a backend payload into something renderable, or null for "no lyrics". */
export function toLyrics(payload: LyricsPayloadLike | null | undefined): Lyrics | null {
  if (!payload) return null;
  const source = payload.source ?? null;
  if (payload.synced_lrc) {
    const parsed = parseLrc(payload.synced_lrc);
    if (parsed) return { kind: 'synced', items: parsed.items, wordSynced: parsed.wordSynced, source };
  }
  const plainSource = payload.plain ?? payload.synced_lrc ?? '';
  const lines = plainSource
    .split(/\r?\n/)
    .map((l) => clean(l.replace(STAMP, '').replace(WORD_STAMP, '')))
    .filter((l, i, all) => l !== '' || (i > 0 && all[i - 1] !== ''));
  while (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  return lines.some((l) => l !== '') ? { kind: 'static', lines, source } : null;
}

/** Index of the item playing at `t` (last item that has started), or -1 before the first. */
export function activeIndex(items: ReadonlyArray<{ start: number }>, t: number): number {
  let lo = 0;
  let hi = items.length - 1;
  let found = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (items[mid]!.start <= t) {
      found = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return found;
}

/** Number of words of a line that have started at `t`. */
export function sungWords(words: ReadonlyArray<LyricWord>, t: number): number {
  return activeIndex(words, t) + 1;
}

/** Progress 0..1 through an item. */
export function itemProgress(item: { start: number; end: number }, t: number): number {
  const span = item.end - item.start;
  if (span <= 0) return t >= item.end ? 1 : 0;
  return Math.min(1, Math.max(0, (t - item.start) / span));
}
