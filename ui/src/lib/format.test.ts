import { describe, expect, it } from 'vitest';
import { cleanTitle, formatTime } from './format';
import { classifyError, toIpcError } from './ipc';

describe('formatTime', () => {
  it('formats minutes and hours', () => {
    expect(formatTime(0)).toBe('0:00');
    expect(formatTime(197.9)).toBe('3:17');
    expect(formatTime(3725)).toBe('1:02:05');
  });
  it('handles unknown durations', () => {
    expect(formatTime(null)).toBe('--:--');
    expect(formatTime(undefined)).toBe('--:--');
    expect(formatTime(Number.NaN)).toBe('--:--');
  });
});

describe('cleanTitle', () => {
  it('drops upload noise from YouTube titles', () => {
    expect(cleanTitle('Sam Hunt - Sinning With You (Official Audio)')).toBe('Sam Hunt - Sinning With You');
    expect(cleanTitle('Song [Official Lyric Video] | 4K Remastered')).toBe('Song');
    expect(cleanTitle('Track (slowed + reverb) | 1 hour loop')).toBe('Track');
  });
  it('keeps meaningful brackets and never returns empty', () => {
    expect(cleanTitle('Song (feat. Someone)')).toBe('Song (feat. Someone)');
    expect(cleanTitle('(Official Audio)')).toBe('(Official Audio)');
  });
});

describe('error normalization', () => {
  it('classifies the bot check', () => {
    expect(classifyError("Sign in to confirm you're not a bot")).toBe('bot_check');
    expect(toIpcError('connection timed out').kind).toBe('network');
    expect(toIpcError({ kind: 'other', message: 'x' })).toEqual({ kind: 'other', message: 'x' });
    expect(toIpcError({ message: "Sign in to confirm you're not a bot" }).kind).toBe('bot_check');
  });
});
