<script lang="ts">
  import { stage } from '../../lib/stores/stage.svelte';
  import type { Page } from '../../lib/stores/ui.svelte';

  let { page }: { page: Page } = $props();
  let el: HTMLDivElement | undefined = $state();

  $effect(() => {
    if (el) return stage.register(page, el);
  });
</script>

<!-- Placeholder: the shared turntable is positioned over this box. -->
<div class="slot" bind:this={el} aria-hidden="true"></div>

<style>
  .slot {
    width: 100%;
    height: 100%;
    min-height: 0;
  }
</style>
