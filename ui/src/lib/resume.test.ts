import { describe, expect, it } from 'vitest';
import type { Track } from './ipc';
import { RESUME_QUEUE_MAX, decodeResume, encodeResume, resumePosition } from './resume';

function t(id: string, duration = 200): Track {
  return { id, title: `T ${id}`, artists: 'A', duration_secs: duration, cover_url: null, from_youtube: false };
}

describe('resumePosition', () => {
  it('keeps a mid-song position', () => {
    expect(resumePosition(42.5, 200)).toBe(42.5);
  });
  it('restarts near the start', () => {
    expect(resumePosition(1.2, 200)).toBe(0);
  });
  it('restarts near the end', () => {
    expect(resumePosition(197, 200)).toBe(0);
  });
  it('keeps the position when the duration is unknown', () => {
    expect(resumePosition(90, null)).toBe(90);
    expect(resumePosition(90, 0)).toBe(90);
  });
  it('treats NaN as the start', () => {
    expect(resumePosition(Number.NaN, 200)).toBe(0);
  });
});

describe('encode/decodeResume', () => {
  it('round-trips track, position and queue', () => {
    const raw = encodeResume(t('a'), 61.234, [t('b'), t('c')], 123);
    const back = decodeResume(raw);
    expect(back).not.toBeNull();
    expect(back!.track.id).toBe('a');
    expect(back!.position).toBe(61.2);
    expect(back!.queue.map((x) => x.id)).toEqual(['b', 'c']);
    expect(back!.savedAt).toBe(123);
  });
  it('returns null with no track', () => {
    expect(encodeResume(null, 10, [])).toBeNull();
  });
  it('caps the stored queue', () => {
    const q = Array.from({ length: RESUME_QUEUE_MAX + 20 }, (_, i) => t(`q${i}`));
    expect(decodeResume(encodeResume(t('a'), 5, q))!.queue).toHaveLength(RESUME_QUEUE_MAX);
  });
  it('rejects malformed data', () => {
    expect(decodeResume(null)).toBeNull();
    expect(decodeResume('not json')).toBeNull();
    expect(decodeResume('{"v":2,"track":{"id":"a","title":"x","artists":"y"}}')).toBeNull();
    expect(decodeResume('{"v":1,"track":{"id":""}}')).toBeNull();
  });
  it('drops invalid queue entries and bad positions', () => {
    const raw = JSON.stringify({ v: 1, track: t('a'), position: -4, queue: [t('b'), { id: 3 }, null] });
    const back = decodeResume(raw)!;
    expect(back.position).toBe(0);
    expect(back.queue.map((x) => x.id)).toEqual(['b']);
  });
});
