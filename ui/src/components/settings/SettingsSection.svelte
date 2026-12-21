<script lang="ts">
  /** A Settings section: catalogue number, serif title, one-line lede, then its rows. */
  import type { Snippet } from 'svelte';
  import { sectionNumber, type SettingsSectionInfo } from './sections';

  let { info, children }: { info: SettingsSectionInfo; children: Snippet } = $props();
  const titleId = $props.id();
</script>

<section class="section" aria-labelledby={titleId}>
  <header class="head">
    <span class="poster-label">No. {sectionNumber(info.id)}</span>
    <h2 class="title" id={titleId}>{info.label}</h2>
    <p class="lede">{info.lede}</p>
  </header>
  <div class="rows">{@render children()}</div>
</section>

<style>
  .head {
    display: grid;
    gap: var(--space-1);
    padding-bottom: var(--space-4);
  }
  .title {
    margin: 0;
    font-family: var(--font-serif);
    font-weight: 400;
    font-size: clamp(34px, 5cqi, 52px);
    line-height: 0.95;
    letter-spacing: -0.01em;
  }
  .lede {
    margin: 0;
    font-size: var(--text-md);
    color: var(--s-muted);
  }
  .rows {
    border-bottom: 1px solid var(--s-line);
  }
</style>
