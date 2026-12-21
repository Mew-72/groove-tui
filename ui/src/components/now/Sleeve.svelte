<script lang="ts">
  /**
   * The album sleeve the turntable's record lives in. Rendered by Turntable (its `sleeve`
   * snippet) in the turntable's own box, above the record, so a record sliding left goes in
   * through the open right edge. Track change: the new sleeve slides in from behind as the old
   * one fades (transform + opacity only; instant under reduced motion).
   */
  import { cubicOut } from 'svelte/easing';
  import type { Track } from '../../lib/ipc';
  import { ui } from '../../lib/stores/ui.svelte';
  import Cover from '../Cover.svelte';
  import { sleeveBox } from '../turntable/sleeve';

  let { track }: { track: Track | null } = $props();
  const box = sleeveBox();
  const key = $derived(track?.id ?? '__blank');

  function slideIn(_node: Element) {
    return {
      duration: ui.reducedMotion ? 0 : 900,
      easing: cubicOut,
      css: (t: number, u: number) => `transform: translateX(${(-u * 7).toFixed(2)}%); opacity: ${Math.min(1, t * 1.6).toFixed(3)}`,
    };
  }
  function fadeOut(_node: Element) {
    return { duration: ui.reducedMotion ? 0 : 520, css: (t: number) => `opacity: ${t.toFixed(3)}` };
  }
</script>

<div class="sleeve" style:left={box.left} style:top={box.top} style:width={box.width} style:height={box.height} aria-hidden="true">
  {#key key}
    <div class="face" in:slideIn out:fadeOut>
      {#if track}
        <Cover url={track.cover_url} cssPx={480} eager>
          <span class="brand"><span class="pixel">Groove/33</span></span>
        </Cover>
      {:else}
        <span class="brand">
          <span class="stripes"></span>
          <span class="pixel mark">Groove<span class="slash">/</span>33</span>
          <span class="foot">Long play · 33⅓</span>
        </span>
      {/if}
      <!-- Paper edge light on the spine, shade at the open edge where the record goes in. -->
      <span class="edge"></span>
    </div>
  {/key}
</div>

<style>
  .sleeve {
    position: absolute;
    container-type: inline-size;
    --acc: var(--art-accent, #3b1f6e);
    --acc2: var(--art-accent2, #c4a0e8);
  }
  .face {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: var(--acc);
    box-shadow:
      0 0 0 1px color-mix(in oklab, var(--fg) 12%, transparent),
      18px 30px 60px -28px rgba(0, 0, 0, 0.6),
      0 0 64px -24px var(--art-glow, transparent);
    transition: background-color var(--poster-fade, 0.6s);
  }
  .face :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .edge {
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.12), transparent 4%, transparent 93%, rgba(0, 0, 0, 0.32));
    pointer-events: none;
  }
  .brand {
    position: absolute;
    inset: 0;
    display: grid;
    align-content: space-between;
    padding: 9%;
    background: var(--acc);
    color: color-mix(in oklab, var(--acc) 12%, #fff);
  }
  .stripes {
    position: absolute;
    left: 0;
    right: 0;
    top: 46%;
    height: 22%;
    background: repeating-linear-gradient(180deg, var(--acc2) 0 6px, transparent 6px 12px);
    opacity: 0.85;
  }
  .mark {
    position: relative;
    font-size: clamp(12px, 9cqw, 30px);
  }
  .slash {
    opacity: 0.5;
  }
  .foot {
    position: relative;
    align-self: end;
    font-size: 10px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
  }
</style>
