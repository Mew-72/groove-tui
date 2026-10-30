/** 197 -> "3:17", 3725 -> "1:02:05". Unknown -> "--:--". */
export function formatTime(secs: number | null | undefined): string {
  if (secs === null || secs === undefined || !Number.isFinite(secs) || secs < 0) return '--:--';
  const total = Math.floor(secs);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const ss = String(s).padStart(2, '0');
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
}

/** Spoken form for screen readers: "3 minutes 17 seconds". */
export function spokenTime(secs: number): string {
  const total = Math.max(0, Math.floor(secs));
  const m = Math.floor(total / 60);
  const s = total % 60;
  const parts: string[] = [];
  if (m > 0) parts.push(`${m} minute${m === 1 ? '' : 's'}`);
  parts.push(`${s} second${s === 1 ? '' : 's'}`);
  return parts.join(' ');
}

const NOISE =
  /\s*[([]\s*(official|lyric|lyrics|audio|video|visuali[sz]er|hd|hq|4k|remaster|full|live|slowed|reverb|1 hour|loop)[^)\]]*[)\]]/gi;
const TRAILING_PIPE = /\s+\|\s+.*$/;

/**
 * Shorter display title for long YouTube upload names, e.g.
 * "Artist - Song (Official Audio) | 4K" -> "Artist - Song". The full title stays available
 * as a tooltip / accessible name. Never returns an empty string.
 */
export function cleanTitle(title: string): string {
  const cleaned = title.replace(NOISE, '').replace(TRAILING_PIPE, '').replace(/\s{2,}/g, ' ').trim();
  return cleaned.length > 0 ? cleaned : title.trim();
}
