<script lang="ts">
  /**
   * Cover-art <img> with fast sizing, a resilient fallback chain and a fade-in.
   *
   *  - `coverChain(url, cssPx)` gives an ordered list of srcs (sized -> original -> hqdefault).
   *    On each error we advance to the next; an exhausted chain is retried with back-off
   *    (`retryDelay`) before the placeholder shows, covering a burst of failures while the
   *    backend is busy starting a stream.
   *  - State resets only when the chain's *value* changes (`chainKey`). Parents hand us a new
   *    track object on every player/queue/library event; the url string is the same, so the
   *    loaded image must stay put. (Resetting on the new array identity used to drop `loaded`
   *    while the src stayed equal, so no new `load` fired and the cover stayed invisible.)
   *  - A src that decoded once this session (`loadedCovers`) shows at once on re-mount; a
   *    cached image (`img.complete`) shows immediately too (its `load` may never fire).
   */
  import { untrack } from 'svelte';
  import { chainKey, coverChain, loadedCovers, retryDelay, startStep } from '../lib/cover';
  import type { Snippet } from 'svelte';

  let {
    url,
    cssPx,
    alt = '',
    eager = false,
    priority = false,
    children,
  }: {
    url: string | null | undefined;
    /** Logical render size (longest edge). Used both for sizing and the chain. */
    cssPx: number;
    alt?: string;
    /** Load immediately instead of lazily (first few visible rows). */
    eager?: boolean;
    /** fetchpriority="high". */
    priority?: boolean;
    /** Placeholder shown while there is no url or the chain is exhausted. */
    children?: Snippet;
  } = $props();

  const chain = $derived(coverChain(url, cssPx));
  /** A string, so it only changes (and only triggers the reset) when the cover really does. */
  const key = $derived(chainKey(chain));

  function initial(): { step: number; loaded: boolean } {
    const c = coverChain(url, cssPx);
    const s = startStep(c, loadedCovers);
    return { step: s, loaded: loadedCovers.has(c[s]) };
  }
  const init = initial();
  let step = $state(init.step);
  let loaded = $state(init.loaded);
  let failed = $state(false);
  /** Bumped on a retry to re-mount the <img>, so an unchanged src is requested again. */
  let attempt = $state(0);
  let retryTimer: ReturnType<typeof setTimeout> | undefined;
  let shownKey = untrack(() => key);

  const src = $derived(chain[step] ?? '');
  let imgEl: HTMLImageElement | undefined = $state();

  // Reset only when the cover actually changes.
  $effect.pre(() => {
    const k = key;
    if (k === shownKey) return;
    shownKey = k;
    untrack(() => {
      clearTimeout(retryTimer);
      const s = startStep(chain, loadedCovers);
      step = s;
      loaded = loadedCovers.has(chain[s]);
      failed = false;
      attempt = 0;
    });
  });

  $effect(() => () => clearTimeout(retryTimer));

  // Cached images may never fire `load`; detect via `complete` whenever the element/src changes.
  $effect(() => {
    void src;
    const node = imgEl;
    if (!node) return;
    queueMicrotask(() => {
      if (imgEl === node && node.complete && node.naturalWidth > 0) markLoaded(node);
    });
  });

  function markLoaded(img: HTMLImageElement) {
    loaded = true;
    loadedCovers.add(img.getAttribute('src'));
  }

  function onLoad(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    // Guard against a 0x0 "load" (some broken responses); treat as an error.
    if (img.naturalWidth === 0) {
      onError();
      return;
    }
    markLoaded(img);
  }

  function onError() {
    loadedCovers.delete(src);
    if (step < chain.length - 1) {
      step += 1;
      loaded = loadedCovers.has(chain[step]);
      return;
    }
    // Exhausted the chain: retry from the top with back-off for transient failures.
    const delay = retryDelay(attempt);
    if (delay === null) {
      failed = true;
      return;
    }
    clearTimeout(retryTimer);
    const k = key;
    retryTimer = setTimeout(() => {
      if (k !== shownKey) return;
      step = 0;
      loaded = false;
      attempt += 1;
    }, delay);
  }
</script>

{#if src && !failed}
  {#key attempt}
    <img
      class="cover"
      class:loaded
      bind:this={imgEl}
      {src}
      {alt}
      loading={eager ? 'eager' : 'lazy'}
      fetchpriority={priority ? 'high' : 'auto'}
      decoding="async"
      draggable="false"
      onload={onLoad}
      onerror={onError}
    />
  {/key}
{:else}
  <span class="placeholder">{@render children?.()}</span>
{/if}

<style>
  .cover {
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
    transition: opacity var(--dur-3, 320ms) var(--ease-out, ease);
  }
  .cover.loaded {
    opacity: 1;
  }
  :global([data-motion='reduced']) .cover {
    transition: none;
  }
  .placeholder {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
  }
</style>
