<script lang="ts">
  import { href } from '../state/router.svelte';
  import { S } from '../strings';

  // arXiv or Google Scholar: the tabs of two guide cards. The current one is joined to the search box below it and has
  // the stamp on its upper edge. The words of the search go along.
  let { source, text, from, to }: { source: 'arxiv' | 'scholar'; text: string; from: string; to: string } = $props();
  const tabs = $derived([
    { key: 'arxiv', label: S.discover.sources.arxiv, href: href.discover({ q: text.trim(), from, to }) },
    { key: 'scholar', label: S.discover.sources.scholar, href: href.discover({ source: 'scholar', q: text.trim(), from, to }) },
  ]);
</script>

<nav aria-label={S.discover.sourceLabel} class="relative z-20 -mb-px pl-3">
  <ul class="flex gap-1">
    {#each tabs as tab (tab.key)}
      <li><a href={tab.href} class="tab" aria-current={tab.key === source ? 'page' : undefined}>{tab.label}</a></li>
    {/each}
  </ul>
</nav>

<style>
  .tab {
    position: relative;
    display: flex;
    align-items: center;
    min-height: 2.375rem;
    padding: 0 1rem;
    border: 1px solid transparent;
    border-bottom: 0;
    border-radius: var(--radius-ctl) var(--radius-ctl) 0 0;
    color: var(--ink-3);
    font-size: 0.875rem;
    font-weight: 600;
    transition:
      color 120ms,
      background-color 120ms;
  }
  .tab:hover {
    background: color-mix(in oklab, var(--raised) 60%, transparent);
    color: var(--ink);
  }
  .tab:focus-visible {
    outline-offset: -2px;
    border-radius: var(--radius-ctl) var(--radius-ctl) 0 0;
  }
  /* The current tab: the same paper as the box, with no edge between them. */
  .tab[aria-current='page'] {
    border-color: var(--control);
    background: var(--surface);
    color: var(--ink);
  }
  .tab[aria-current='page']::before {
    content: '';
    position: absolute;
    inset: -1px -1px auto;
    height: 3px;
    border-radius: var(--radius-ctl) var(--radius-ctl) 0 0;
    background: var(--stamp);
  }
  /* Forced colors remove the stamp line: underline the current tab instead. */
  @media (forced-colors: active) {
    .tab[aria-current='page'] {
      text-decoration: underline 2px;
      text-underline-offset: 4px;
    }
  }
</style>
