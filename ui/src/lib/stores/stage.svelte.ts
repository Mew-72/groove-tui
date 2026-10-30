import { untrack } from 'svelte';
import type { Page } from './ui.svelte';

/**
 * Registry of turntable slots. Each page renders an empty `TurntableSlot`; the single
 * persistent turntable is laid out over the current page's slot and FLIP-animated between them.
 */
class StageStore {
  slots = $state.raw<Partial<Record<Page, HTMLElement>>>({});

  /** Called from an effect; reads are untracked so registering doesn't re-trigger it. */
  register(page: Page, el: HTMLElement): () => void {
    untrack(() => {
      this.slots = { ...this.slots, [page]: el };
    });
    return () => {
      untrack(() => {
        if (this.slots[page] !== el) return;
        const next = { ...this.slots };
        delete next[page];
        this.slots = next;
      });
    };
  }
}

export const stage = new StageStore();
