import { describe, expect, it } from 'vitest';
import { depthOffset, lerp } from './parallax';

describe('depthOffset', () => {
  it('is zero at the centre and for depth 0', () => {
    expect(depthOffset(0.5, 0, 0, 20)).toEqual({ x: 0, y: 0 });
    expect(depthOffset(0, 1, -1, 20)).toEqual({ x: 0, y: 0 });
  });
  it('scales with depth and strength', () => {
    expect(depthOffset(0.5, 1, -1, 20)).toEqual({ x: 10, y: -10 });
    expect(depthOffset(1, 0.5, 0.25, 40)).toEqual({ x: 20, y: 10 });
  });
  it('negative depth moves against the pointer', () => {
    expect(depthOffset(-0.3, 1, 1, 10)).toEqual({ x: -3, y: -3 });
  });
  it('clamps the pointer to -1..1', () => {
    expect(depthOffset(1, 5, -5, 10)).toEqual({ x: 10, y: -10 });
  });
});

describe('lerp', () => {
  it('moves a fraction toward the target', () => {
    expect(lerp(0, 10, 0.1)).toBeCloseTo(1);
    expect(lerp(10, 10, 0.5)).toBe(10);
  });
});
