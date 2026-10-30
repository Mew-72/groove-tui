/**
 * One shared requestAnimationFrame clock. Components read `clock.now` inside `$derived` to
 * re-render once per frame, but only while someone holds a `clock.hold()` lease, so an idle
 * app does no per-frame work.
 */
class FrameClock {
  now = $state(typeof performance !== 'undefined' ? performance.now() : 0);
  private holders = 0;
  private raf = 0;

  /** Keep the clock ticking until the returned function is called. */
  hold(): () => void {
    this.holders++;
    this.start();
    let released = false;
    return () => {
      if (released) return;
      released = true;
      this.holders--;
    };
  }

  /** Update `now` once (e.g. after a seek while paused). */
  touch(): void {
    this.now = performance.now();
  }

  private start() {
    if (this.raf || typeof requestAnimationFrame === 'undefined') return;
    const tick = (t: number) => {
      this.now = t;
      if (this.holders > 0) {
        this.raf = requestAnimationFrame(tick);
      } else {
        this.raf = 0;
      }
    };
    this.raf = requestAnimationFrame(tick);
  }
}

export const clock = new FrameClock();
