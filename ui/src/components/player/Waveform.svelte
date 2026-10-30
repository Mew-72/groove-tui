<script lang="ts">
  import { untrack } from 'svelte';
  import { player } from '../../lib/stores/player.svelte';

  let { size = 22 }: { size?: number } = $props();

  // The newest level drives the middle bar; older ones ripple outwards.
  const WEIGHTS = [0.55, 0.85, 1, 0.8, 0.5];
  const ORDER = [2, 1, 3, 0, 4];
  let history = $state([0, 0, 0, 0, 0]);

  $effect(() => {
    const level = player.level;
    untrack(() => {
      history = [level, ...history.slice(0, 4)];
    });
  });

  const scales = $derived(
    WEIGHTS.map((w, i) => {
      const age = ORDER.indexOf(i);
      const level = history[Math.min(age, 4)] ?? 0;
      return Math.max(0.16, Math.min(1, 0.16 + level * w * 1.9));
    }),
  );
</script>

<span class="wave" class:live={player.status === 'playing'} style:--size="{size}px" aria-hidden="true">
  {#each scales as s, i (i)}
    <span class="bar" style:transform="scaleY({s})"></span>
  {/each}
</span>

<style>
  .wave {
    display: inline-flex;
    align-items: center;
    gap: calc(var(--size) * 0.09);
    height: var(--size);
    width: var(--size);
    justify-content: center;
    opacity: 0.55;
    transition: opacity var(--dur-3);
  }
  .live {
    opacity: 1;
  }
  .bar {
    width: calc(var(--size) * 0.1);
    height: 100%;
    border-radius: 2px;
    background: currentColor;
    transform-origin: 50% 50%;
    transition: transform 90ms linear;
  }
</style>
