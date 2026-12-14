<script lang="ts">
  import { href } from '../state/router.svelte';
  import { S } from '../strings';

  // arXiv or Google Scholar. The words of the search go along.
  let { source, text, from, to }: { source: 'arxiv' | 'scholar'; text: string; from: string; to: string } = $props();
  const tabs = $derived([
    { key: 'arxiv', label: S.discover.sources.arxiv, href: href.discover({ q: text.trim(), from, to }) },
    { key: 'scholar', label: S.discover.sources.scholar, href: href.discover({ source: 'scholar', q: text.trim(), from, to }) },
  ]);
</script>

<nav aria-label={S.discover.sourceLabel}>
  <ul class="flex gap-5">
    {#each tabs as tab (tab.key)}
      <li><a href={tab.href} class="tab block pb-2 font-medium text-ink-3 hover:text-ink aria-[current=page]:font-semibold aria-[current=page]:text-ink" aria-current={tab.key === source ? 'page' : undefined}>{tab.label}</a></li>
    {/each}
  </ul>
</nav>

<style>
  .tab {
    position: relative;
  }
  .tab[aria-current='page']::after {
    content: '';
    position: absolute;
    inset: auto 0 0;
    height: 2px;
    background: var(--ink);
  }
</style>
