/**
 * Startup splash phase, shared so the page under it can time its entrance to the splash's
 * exit without polling the DOM:
 *   'showing' -> the splash covers the app
 *   'leaving' -> the splash has started to lift (entrances should start now)
 *   'done'    -> the splash is gone (or there never was one)
 */
export type SplashPhase = 'showing' | 'leaving' | 'done';

class SplashStore {
  phase = $state<SplashPhase>('showing');
  /** True once the app underneath may be seen (the splash is lifting or gone). */
  revealed = $derived(this.phase !== 'showing');
}

export const splash = new SplashStore();
