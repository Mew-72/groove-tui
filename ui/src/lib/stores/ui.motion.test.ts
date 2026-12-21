import { describe, expect, it } from 'vitest';
import { resolveReducedMotion } from './ui.svelte';

describe('resolveReducedMotion', () => {
  it('follows the OS when the choice is "system"', () => {
    expect(resolveReducedMotion('system', true)).toBe(true);
    expect(resolveReducedMotion('system', false)).toBe(false);
  });
  it('an explicit in-app choice wins over the OS', () => {
    expect(resolveReducedMotion('reduce', false)).toBe(true);
    expect(resolveReducedMotion('full', true)).toBe(false);
  });
});
