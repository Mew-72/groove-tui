/**
 * Cover-art URL helpers. Pure functions (no DOM) so they are unit-testable; the only
 * environment touch is an optional devicePixelRatio read, which callers may override.
 *
 * Two providers serve almost every cover:
 *  - googleusercontent / ggpht: a trailing `=w..-h..[-flags]` sizing segment. Rewriting it to
 *    a small square (`=w120-h120-l90-rj`) drops a 544x544 (~50-110 KB) image to ~6 KB.
 *  - i.ytimg: `/vi/<id>/<name>.jpg`. `mqdefault.jpg` (~13 KB) always exists; `hqdefault.jpg`
 *    (~30 KB) always exists; `hq720.jpg` is large and NOT present for every video.
 */

/** Rounds a logical CSS size up to a device-pixel size, clamped to sane bounds. */
export function pixelSize(cssPx: number, dpr = currentDpr()): number {
  const ratio = Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
  const px = Math.ceil(cssPx * ratio);
  return Math.max(32, Math.min(1080, px));
}

function currentDpr(): number {
  if (typeof globalThis !== 'undefined') {
    const dpr = (globalThis as { devicePixelRatio?: number }).devicePixelRatio;
    if (typeof dpr === 'number' && dpr > 0) return dpr;
  }
  return 1;
}

const GOOGLE_HOST = /(^|\.)((googleusercontent|ggpht)\.com)$/i;
const YTIMG_HOST = /(^|\.)ytimg\.com$/i;
/** The trailing `=w544-h544-l90-rj-...` (or `=s544-...`) sizing segment. */
const GOOGLE_SIZE_SEG = /=[-\w]+$/;
/** i.ytimg path: /vi[_webp]/<id>/<name>.(jpg|webp) */
const YTIMG_PATH = /^\/vi(?:_webp)?\/([^/]+)\/[^/]+\.(?:jpg|webp)$/i;

function parse(url: string): URL | null {
  try {
    return new URL(url);
  } catch {
    return null;
  }
}

/**
 * Returns `url` rewritten to request roughly `cssPx` logical pixels (scaled by `dpr`).
 * Unrecognized hosts and unparseable strings are returned unchanged.
 */
export function coverAt(url: string | null | undefined, cssPx: number, dpr = currentDpr()): string {
  if (!url) return '';
  const u = parse(url);
  if (!u) return url;
  const n = pixelSize(cssPx, dpr);

  if (GOOGLE_HOST.test(u.hostname)) {
    // Replace (or append) the sizing segment on the last path part.
    const path = u.pathname;
    const seg = `=w${n}-h${n}-l90-rj`;
    u.pathname = GOOGLE_SIZE_SEG.test(path) ? path.replace(GOOGLE_SIZE_SEG, seg) : `${path}${seg}`;
    return u.toString();
  }

  if (YTIMG_HOST.test(u.hostname)) {
    const m = u.pathname.match(YTIMG_PATH);
    if (m) {
      const id = m[1]!;
      const name = n <= 120 ? 'mqdefault' : 'hqdefault';
      return `${u.origin}/vi/${id}/${name}.jpg`;
    }
  }

  return url;
}

/** The i.ytimg `hqdefault` form of a YouTube cover, or null if `url` is not an i.ytimg URL. */
export function ytimgHqDefault(url: string | null | undefined): string | null {
  if (!url) return null;
  const u = parse(url);
  if (!u || !YTIMG_HOST.test(u.hostname)) return null;
  const m = u.pathname.match(YTIMG_PATH);
  if (!m) return null;
  return `${u.origin}/vi/${m[1]!}/hqdefault.jpg`;
}

/**
 * Ordered, de-duplicated list of srcs to try for a cover, best first:
 *   sized  ->  original  ->  i.ytimg hqdefault (if applicable)
 * A component walks this on each `onerror`; running off the end means show the placeholder.
 */
export function coverChain(url: string | null | undefined, cssPx: number, dpr = currentDpr()): string[] {
  if (!url) return [];
  const chain = [coverAt(url, cssPx, dpr), url];
  const hq = ytimgHqDefault(url);
  if (hq) chain.push(hq);
  const seen = new Set<string>();
  return chain.filter((s) => s && !seen.has(s) && (seen.add(s), true));
}

/** A value-comparable identity for a chain: unchanged while the cover itself is unchanged. */
export function chainKey(chain: readonly string[]): string {
  return chain.join('\n');
}

/**
 * Bounded, insertion-ordered set of srcs that have decoded successfully this session. A cover
 * re-mounted (a list re-render, a page switch) with a known-good src shows at once instead of
 * fading in from nothing. Oldest entries are evicted past `max`.
 */
export class LoadedSet {
  private items = new Set<string>();
  private readonly max: number;
  constructor(max = 600) {
    this.max = max;
  }

  has(src: string | null | undefined): boolean {
    return !!src && this.items.has(src);
  }

  add(src: string | null | undefined): void {
    if (!src) return;
    // Re-insert so a recently used src is the last to be evicted.
    this.items.delete(src);
    this.items.add(src);
    while (this.items.size > this.max) {
      const oldest = this.items.values().next().value;
      if (oldest === undefined) break;
      this.items.delete(oldest);
    }
  }

  delete(src: string | null | undefined): void {
    if (src) this.items.delete(src);
  }

  get size(): number {
    return this.items.size;
  }
}

/** Session-wide record of decoded cover srcs (shared by every Cover). */
export const loadedCovers = new LoadedSet();

/** Where to start walking `chain`: the first src already known to load, else the top. */
export function startStep(chain: readonly string[], known: Pick<LoadedSet, 'has'>): number {
  const i = chain.findIndex((s) => known.has(s));
  return i < 0 ? 0 : i;
}

/** Back-off before re-trying an exhausted chain (`attempt` counts from 0); null = give up. */
export function retryDelay(attempt: number, delays: readonly number[] = [1200, 4000]): number | null {
  return attempt >= 0 && attempt < delays.length ? delays[attempt]! : null;
}
