<script lang="ts">
  import { tex } from '../tex';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';

  // Each name is a search for its papers. Some papers have thousands of authors.
  let { authors, first = 6 }: { authors: string[]; first?: number } = $props();
  let all = $state(false);
  const shown = $derived(all || authors.length <= first + 1 ? authors : authors.slice(0, first));
</script>

<!-- One line on purpose: a line break here would be a space before each comma. -->
<!-- prettier-ignore -->
{#if authors.length}{#each shown as name, i (i)}{#if i}{', '}{/if}<a class="hover:text-ink hover:underline" href={href.author(name)} title={S.paper.authorSearch(tex(name))}>{tex(name)}</a>{/each}{#if shown.length < authors.length}{' '}<button type="button" class="font-semibold text-ink-2 underline decoration-line-strong underline-offset-3 hover:text-ink" onclick={() => (all = true)}>{S.paper.moreAuthors(authors.length - shown.length)}</button>{/if}{:else}{S.paper.noAuthors}{/if}
