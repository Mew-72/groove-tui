/**
 * Formerly: vertical-gesture page navigation (wheel / touchpad / touch flicks turned pages).
 * Retired: pages change only through the side menu and the 1-4 keys, so wheel and touch
 * gestures are left entirely to scrolling. `pageSwipe` is a no-op kept for compatibility.
 *
 * The pure gesture helpers below (WheelAccumulator, swipeIntent, scrollableConsumes) are kept
 * and unit-tested in case a component wants a one-gesture-one-step control again; nothing in
 * the app wires them to page switching.
 */

export type Dir = 1 | -1;

export const WHEEL_THRESHOLD = 70; // px of accumulated deltaY for one page
export const WHEEL_COOLDOWN_MS = 600; // minimum time between two page changes (covers the page transition)
export const WHEEL_GAP_MS = 220; // a pause this long ends a wheel gesture (touchpad momentum never pauses)
export const SWIPE_MIN_PX = 50; // pointer travel for a swipe
export const SWIPE_MAX_MS = 700; // must be a quick flick
export const SWIPE_RATIO = 1.3; // mostly vertical: |dy| > ratio * |dx|

/**
 * Turns a stream of wheel events into page steps, ONE per gesture.
 *
 * A gesture is a run of wheel events with no pause of WHEEL_GAP_MS or more. Touchpads keep
 * sending decaying "momentum" events for a second or more after the fingers lift, so a fixed
 * cooldown was not enough: momentum outlived it and flipped a second page. Now, once a gesture
 * fires (or is used by a scroll box, see `block`), everything until the stream goes quiet is
 * ignored, and a new gesture may fire only after WHEEL_COOLDOWN_MS since the last page change.
 */
export class WheelAccumulator {
  private acc = 0;
  private lastFire = -Infinity;
  private lastEvent = -Infinity;
  /** True from a fire (or a block) until the gesture ends. */
  private locked = false;

  constructor(
    private threshold = WHEEL_THRESHOLD,
    private cooldownMs = WHEEL_COOLDOWN_MS,
    private gapMs = WHEEL_GAP_MS,
  ) {}

  reset(): void {
    this.acc = 0;
  }

  /** Marks the current gesture as used by a scroll box: it must never turn the page. */
  block(now: number): void {
    this.acc = 0;
    this.locked = true;
    this.lastEvent = now;
  }

  /** Feed one wheel event; returns a direction to navigate, or null. */
  feed(deltaY: number, now: number): Dir | null {
    const newGesture = now - this.lastEvent >= this.gapMs;
    this.lastEvent = now;
    if (newGesture) {
      this.acc = 0;
      // A quiet gap ends the lock, but never sooner than the cooldown after a page change.
      if (now - this.lastFire >= this.cooldownMs) this.locked = false;
    }
    if (this.locked) return null;

    // Reversal resets.
    if ((this.acc > 0 && deltaY < 0) || (this.acc < 0 && deltaY > 0)) this.acc = 0;
    this.acc += deltaY;
    if (Math.abs(this.acc) < this.threshold) return null;

    const dir: Dir = this.acc > 0 ? 1 : -1;
    this.lastFire = now;
    this.acc = 0;
    this.locked = true;
    return dir;
  }
}

/** A quick, mostly-vertical pointer drag -> a page direction, else null. */
export function swipeIntent(dx: number, dy: number, dtMs: number): Dir | null {
  if (dtMs > SWIPE_MAX_MS) return null;
  if (Math.abs(dy) < SWIPE_MIN_PX) return null;
  if (Math.abs(dy) < SWIPE_RATIO * Math.abs(dx)) return null;
  // Swipe UP (dy negative) = go to next page (down the stack).
  return dy < 0 ? 1 : -1;
}

/**
 * Walks up from `target` to `root`, returning true if any ancestor can still scroll in the
 * direction the gesture would move content, or is a control that uses vertical gestures itself.
 * `dir` is the page direction: +1 (next, swipe up / wheel down) wants to scroll content DOWN,
 * so a box that is not yet at its bottom should win.
 */
export function scrollableConsumes(target: Element | null, root: Element, dir: Dir): boolean {
  let node: Element | null = target;
  const stop = root.parentElement;
  while (node && node !== stop) {
    const tag = node.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true;
    if (node.getAttribute('role') === 'slider') return true;
    // Areas that scroll themselves with overflow:hidden (the synced lyrics) mark this.
    if (node.hasAttribute('data-own-scroll')) return true;
    if (node instanceof HTMLElement) {
      if (node.isContentEditable) return true;
      if (isScrollableInDir(node, dir)) return true;
    }
    node = node.parentElement;
  }
  return false;
}

function isScrollableInDir(el: HTMLElement, dir: Dir): boolean {
  const overflowY = getComputedStyle(el).overflowY;
  const scrollable = overflowY === 'auto' || overflowY === 'scroll';
  if (!scrollable) return false;
  const max = el.scrollHeight - el.clientHeight;
  if (max <= 1) return false;
  const top = el.scrollTop;
  // dir +1 (content moves down) needs room below; dir -1 needs room above.
  return dir > 0 ? top < max - 1 : top > 1;
}

export interface SwipeOpts {
  /** Navigate one page in `dir`. */
  navigate: (dir: Dir) => void;
  /** When present and false, the gesture is ignored entirely. */
  enabled?: () => boolean;
}

/**
 * Retired Svelte action. Page switching by wheel, trackpad and touch was replaced by the side
 * menu (components/nav/SideNav) and the 1-4 keys: a scroll gesture now only ever scrolls.
 * Kept as a no-op so any page still using `use:pageSwipe` compiles; it attaches no listeners.
 */
export function pageSwipe(_node: HTMLElement, _opts: SwipeOpts) {
  return {
    update(_next: SwipeOpts) {},
    destroy() {},
  };
}
