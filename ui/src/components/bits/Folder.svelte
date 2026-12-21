<script module lang="ts">
  /**
   * Folder, from Svelte Bits (https://sveltebits.xyz/components/folder) by David Haz,
   * MIT + Commons Clause. Ported for Groove: the upstream Tailwind classes are rewritten as
   * scoped CSS, the scaled folder reserves its real layout size, and the toggle carries an
   * accessible name and aria-expanded. Geometry, colours and motion are the upstream ones.
   */
  import type { Snippet } from 'svelte';
  export type FolderItem = Snippet | string | null;
</script>

<script lang="ts">
  type Props = {
    color?: string;
    size?: number;
    items?: FolderItem[];
    class?: string;
    /** Accessible name for the toggle. */
    label?: string;
    /** Open state, bindable so the parent can react to it. */
    open?: boolean;
    /**
     * Groove: false makes the folder purely decorative (no toggle, no focus stop), for a card
     * whose whole surface is the click target. Pair it with `peek` to show the hover lift.
     */
    interactive?: boolean;
    /** Groove: force the hover "peek" look (papers and flaps lift), e.g. on card hover. */
    peek?: boolean;
  };

  let {
    color = '#FF8A4C',
    size = 1,
    items = [],
    class: className = '',
    label = 'Folder',
    open = $bindable(false),
    interactive = true,
    peek = false,
  }: Props = $props();

  function darkenColor(hex: string, percent: number): string {
    let c = hex.startsWith('#') ? hex.slice(1) : hex;
    if (c.length === 3)
      c = c
        .split('')
        .map((ch) => ch + ch)
        .join('');
    const n = parseInt(c, 16);
    let r = (n >> 16) & 0xff,
      g = (n >> 8) & 0xff,
      b = n & 0xff;
    r = Math.max(0, Math.min(255, Math.floor(r * (1 - percent))));
    g = Math.max(0, Math.min(255, Math.floor(g * (1 - percent))));
    b = Math.max(0, Math.min(255, Math.floor(b * (1 - percent))));
    return '#' + ((1 << 24) + (r << 16) + (g << 8) + b).toString(16).slice(1).toUpperCase();
  }

  const maxItems = 3;
  const papers = $derived.by(() => {
    const arr: FolderItem[] = (items ?? []).slice(0, maxItems);
    while (arr.length < maxItems) arr.push(null);
    return arr;
  });

  let paperOffsets = $state<{ x: number; y: number }[]>(Array.from({ length: maxItems }, () => ({ x: 0, y: 0 })));

  // Groove: a non-hex colour (e.g. `var(--art-accent)`) is darkened with color-mix instead.
  const folderBackColor = $derived(
    /^#?[0-9a-f]{3}([0-9a-f]{3})?$/i.test(color) ? darkenColor(color, 0.08) : `color-mix(in oklab, ${color} 88%, #000)`,
  );
  const paper1 = $derived(darkenColor('#ffffff', 0.1));
  const paper2 = $derived(darkenColor('#ffffff', 0.05));
  const paper3 = '#ffffff';

  function handleClick() {
    const wasOpen = open;
    open = !open;
    if (wasOpen) paperOffsets = Array.from({ length: maxItems }, () => ({ x: 0, y: 0 }));
  }
  function onPaperMove(e: MouseEvent, i: number) {
    if (!open) return;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    paperOffsets = paperOffsets.map((p, idx) =>
      idx === i ? { x: (e.clientX - cx) * 0.15, y: (e.clientY - cy) * 0.15 } : p,
    );
  }
  function onPaperLeave(_e: MouseEvent, i: number) {
    paperOffsets = paperOffsets.map((p, idx) => (idx === i ? { x: 0, y: 0 } : p));
  }
  function getOpenTransform(i: number): string {
    if (i === 0) return 'translate(-120%, -70%) rotate(-15deg)';
    if (i === 1) return 'translate(10%, -70%) rotate(15deg)';
    if (i === 2) return 'translate(-50%, -100%) rotate(5deg)';
    return '';
  }
</script>

{#snippet body()}
  <div class="back" style:background-color={folderBackColor}>
    <span class="tab" style:background-color={folderBackColor}></span>
    {#each papers as item, i (i)}
      <div
        onmousemove={(e) => onPaperMove(e, i)}
        onmouseleave={(e) => onPaperLeave(e, i)}
        role="presentation"
        class="paper p{i}"
        style:background-color={i === 0 ? paper1 : i === 1 ? paper2 : paper3}
        style:transform={open ? `${getOpenTransform(i)} translate(${paperOffsets[i]!.x}px, ${paperOffsets[i]!.y}px)` : undefined}
      >
        {#if typeof item === 'string'}{item}{:else if item}{@render (item as Snippet)()}{/if}
      </div>
    {/each}
    <div class="flap right" style:background-color={color}></div>
    <div class="flap left" style:background-color={color}></div>
  </div>
{/snippet}

<!-- The scaled folder keeps its real size in layout (upstream scales a 100x80 box in place). -->
<div class="folder-box {className}" style:width="{100 * size}px" style:height="{80 * size}px">
  <div class="scaler" style:transform="scale({size})">
    {#if interactive}
      <div
        class="group"
        class:open
        class:peek
        style:transform={open ? 'translateY(-8px)' : 'none'}
        onclick={handleClick}
        role="button"
        tabindex="0"
        aria-label={label}
        aria-expanded={open}
        onkeydown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            handleClick();
          }
        }}
      >
        {@render body()}
      </div>
    {:else}
      <!-- Decorative: the surrounding card is the click target. -->
      <div class="group static" class:open class:peek aria-hidden="true">
        {@render body()}
      </div>
    {/if}
  </div>
</div>

<style>
  .folder-box {
    position: relative;
  }
  .scaler {
    width: 100px;
    height: 80px;
    transform-origin: top left;
  }
  .group {
    position: relative;
    cursor: pointer;
    transition: all 200ms cubic-bezier(0.4, 0, 1, 1);
    border-radius: 10px;
  }
  .group:not(.open):hover,
  .group.peek:not(.open) {
    translate: 0 -8px;
  }
  .group.static {
    cursor: inherit;
  }
  .group:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 6px;
  }
  .back {
    position: relative;
    width: 100px;
    height: 80px;
    border-radius: 0 10px 10px 10px;
  }
  .tab {
    position: absolute;
    z-index: 0;
    bottom: 98%;
    left: 0;
    width: 30px;
    height: 10px;
    border-radius: 5px 5px 0 0;
  }
  .paper {
    position: absolute;
    z-index: 20;
    bottom: 10%;
    left: 50%;
    border-radius: 10px;
    overflow: hidden;
    transition: all 300ms cubic-bezier(0.4, 0, 0.2, 1);
  }
  /* Sizes: closed / open. */
  .p0 {
    width: 70%;
    height: 80%;
  }
  .p1 {
    width: 80%;
    height: 70%;
  }
  .p2 {
    width: 90%;
    height: 60%;
  }
  .open .p1,
  .open .p2 {
    height: 80%;
  }
  .group:not(.open) .paper {
    translate: -50% 10%;
  }
  .group:not(.open):hover .paper,
  .group.peek:not(.open) .paper {
    translate: -50% 0;
  }
  .open .paper:hover {
    scale: 1.1;
  }
  .flap {
    position: absolute;
    z-index: 30;
    width: 100%;
    height: 100%;
    transform-origin: bottom;
    border-radius: 5px 10px 10px 10px;
    transition: all 300ms cubic-bezier(0.4, 0, 0.2, 1);
  }
  .group:not(.open):hover .flap.right,
  .group.peek:not(.open) .flap.right,
  .open .flap.right {
    transform: skew(15deg) scaleY(0.6);
  }
  .group:not(.open):hover .flap.left,
  .group.peek:not(.open) .flap.left,
  .open .flap.left {
    transform: skew(-15deg) scaleY(0.6);
  }
  :global([data-motion='reduced']) .group,
  :global([data-motion='reduced']) .paper,
  :global([data-motion='reduced']) .flap {
    transition-duration: 1ms;
  }
</style>
