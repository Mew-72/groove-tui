import { describe, expect, it, vi } from 'vitest';
import {
  pageSwipe,
  SWIPE_MAX_MS,
  swipeIntent,
  WHEEL_COOLDOWN_MS,
  WHEEL_GAP_MS,
  WHEEL_THRESHOLD,
  WheelAccumulator,
} from './page-swipe';

describe('WheelAccumulator', () => {
  it('fires once the accumulated delta crosses the threshold', () => {
    const w = new WheelAccumulator();
    expect(w.feed(30, 0)).toBeNull();
    expect(w.feed(30, 50)).toBeNull();
    expect(w.feed(30, 100)).toBe(1); // 90 > 70
  });

  it('fires -1 for upward (negative) wheel', () => {
    const w = new WheelAccumulator();
    expect(w.feed(-WHEEL_THRESHOLD - 1, 0)).toBe(-1);
  });

  it('one continuous gesture = one page, however long its momentum runs', () => {
    const w = new WheelAccumulator();
    expect(w.feed(100, 0)).toBe(1);
    // touchpad momentum: events every 16ms for 1.5s, well past the cooldown
    for (let t = 16; t < 1500; t += 16) expect(w.feed(40, t)).toBeNull();
  });

  it('a new gesture after a quiet gap fires again', () => {
    const w = new WheelAccumulator();
    expect(w.feed(100, 0)).toBe(1);
    expect(w.feed(100, 100)).toBeNull();
    // quiet for longer than the gap AND past the cooldown since the page change
    expect(w.feed(100, WHEEL_COOLDOWN_MS + WHEEL_GAP_MS)).toBe(1);
  });

  it('a gap alone does not re-arm before the cooldown', () => {
    const w = new WheelAccumulator();
    expect(w.feed(100, 0)).toBe(1);
    expect(w.feed(100, WHEEL_GAP_MS + 10)).toBeNull(); // new gesture, but too soon after the change
  });

  it('a gesture a scroll box used never turns the page, even after the box hits its end', () => {
    const w = new WheelAccumulator();
    w.block(0); // first events scrolled a list
    for (let t = 16; t < 900; t += 16) expect(w.feed(60, t)).toBeNull(); // overshoot at its end
    // a fresh gesture later works
    expect(w.feed(100, 900 + WHEEL_GAP_MS)).toBe(1);
  });

  it('resets the accumulator on a direction reversal', () => {
    const w = new WheelAccumulator();
    expect(w.feed(50, 0)).toBeNull();
    expect(w.feed(-20, 10)).toBeNull(); // reversal clears, acc = -20
    expect(w.feed(-60, 20)).toBe(-1); // -80 crosses
  });

  it('resets after a pause that ends the gesture', () => {
    const w = new WheelAccumulator();
    expect(w.feed(50, 0)).toBeNull();
    // long gap: the earlier 50 is forgotten
    expect(w.feed(50, WHEEL_GAP_MS + 100)).toBeNull();
  });

  it('reset() clears pending accumulation', () => {
    const w = new WheelAccumulator();
    w.feed(50, 0);
    w.reset();
    expect(w.feed(50, 20)).toBeNull(); // only 50 again, below threshold
  });
});

describe('swipeIntent', () => {
  it('maps a quick upward swipe to next (+1)', () => {
    expect(swipeIntent(5, -80, 200)).toBe(1);
  });
  it('maps a quick downward swipe to previous (-1)', () => {
    expect(swipeIntent(-5, 80, 200)).toBe(-1);
  });
  it('ignores short travel', () => {
    expect(swipeIntent(0, -40, 200)).toBeNull();
  });
  it('ignores mostly-horizontal drags', () => {
    expect(swipeIntent(100, -60, 200)).toBeNull();
  });
  it('ignores slow drags past the time budget', () => {
    expect(swipeIntent(0, -120, SWIPE_MAX_MS + 1)).toBeNull();
  });
});

describe('pageSwipe (retired)', () => {
  it('attaches no listeners and never navigates', () => {
    const addEventListener = vi.fn();
    const removeEventListener = vi.fn();
    const node = { addEventListener, removeEventListener } as unknown as HTMLElement;
    const navigate = vi.fn();
    const action = pageSwipe(node, { navigate });
    action.update({ navigate });
    action.destroy();
    expect(addEventListener).not.toHaveBeenCalled();
    expect(removeEventListener).not.toHaveBeenCalled();
    expect(navigate).not.toHaveBeenCalled();
  });
});
