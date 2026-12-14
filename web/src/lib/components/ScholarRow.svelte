<script lang="ts">
  import ExternalLink from '@lucide/svelte/icons/external-link';
  import FileSearch from '@lucide/svelte/icons/file-search';
  import { api, ApiError } from '../api/client';
  import type { NewItem, ScholarItem } from '../api/types';
  import { count } from '../format';
  import { hostOf, safeUrl } from '../paperref';
  import { live } from '../state/live.svelte';
  import { href, router } from '../state/router.svelte';
  import { explain, S } from '../strings';
  import { tex } from '../tex';
  import DownloadButton from './DownloadButton.svelte';
  import Spinner from './Spinner.svelte';

  // A result can have an arXiv id, a link to a PDF, or neither. Each case has its own next step.
  let { item }: { item: ScholarItem } = $props();
  const T = S.scholar;
  const title = $derived(tex(item.title));
  const page = $derived(safeUrl(item.page_url));
  const pdf = $derived(safeUrl(item.pdf_url));
  const cited = $derived(safeUrl(item.cited_by_url));
  const job = $derived(item.arxiv_id ? live.jobOfArxiv(item.arxiv_id) : pdf ? live.jobOfPdf(pdf) : null);
  const order = $derived<NewItem | null>(
    item.arxiv_id
      ? { source: 'arxiv', id: item.arxiv_id }
      : pdf
        ? { source: 'web', pdf_url: pdf, title: item.title, authors: item.authors, year: item.year, doi: null, page_url: page }
        : null,
  );

  let looking = $state(false);
  let answer = $state('');
  async function find() {
    looking = true;
    answer = '';
    try {
      const { paper } = await api.match(item.title, item.authors[0]?.trim().split(/\s+/).at(-1) ?? null);
      if (paper) router.go(href.paper(`${paper.arxiv_id}${paper.version ? `v${paper.version}` : ''}`));
      else answer = T.notOnArxiv;
    } catch (error) {
      if (!(error instanceof ApiError)) throw error;
      answer = explain(error.code).title;
    } finally {
      looking = false;
    }
  }
</script>

<article class="grid gap-x-6 gap-y-3 py-5 sm:grid-cols-[minmax(0,1fr)_auto]" data-testid="scholar-item">
  <div class="min-w-0">
    <h3 class="title text-[1.1875rem] leading-[1.55rem]">
      {#if item.arxiv_id}<a class="hover:underline" href={href.paper(item.arxiv_id)}>{title}</a>{:else if page}<a class="hover:underline" href={page} target="_blank" rel="noopener noreferrer">{title}<span class="sr-only"> {S.common.newTab}</span></a>{:else}{title}{/if}
    </h3>
    <p class="mt-1 text-sm text-ink-2">{item.summary ? tex(item.summary) : item.authors.map(tex).join(', ')}</p>
    {#if item.snippet}<p class="prose mt-1.5 line-clamp-3 max-w-[46rem] text-ink-2">{tex(item.snippet)}</p>{/if}
    <p class="nums mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-ink-3">
      {#if item.year}<span>{item.year}</span>{/if}
      {#if item.cited_by != null}
        {#if cited}<a class="link" href={cited} target="_blank" rel="noopener noreferrer">{T.citedBy(count(item.cited_by))}<span class="sr-only"> {S.common.newTab}</span></a>{:else}<span>{T.citedBy(count(item.cited_by))}</span>{/if}
      {/if}
      {#if page}<a class="inline-flex items-center gap-1 hover:text-ink hover:underline" href={page} target="_blank" rel="noopener noreferrer">{hostOf(page)}<ExternalLink size={12} aria-hidden="true" /><span class="sr-only"> {S.common.newTab}</span></a>{/if}
      <span class="font-medium text-ink-2">{item.arxiv_id ? T.onArxiv : pdf ? T.pdfFrom(hostOf(pdf)) : T.noFile}</span>
    </p>
  </div>
  <div class="flex flex-col items-start gap-1.5 sm:items-end">
    {#if order}
      <DownloadButton id={item.arxiv_id ?? pdf ?? item.title} item={order} {job} {title} />
    {:else}
      <button type="button" class="btn" aria-disabled={looking} aria-label={T.findOf(title)} onclick={() => !looking && find()}>{#if looking}<Spinner size={15} />{T.finding}{:else}<FileSearch size={16} aria-hidden="true" />{T.find}{/if}</button>
    {/if}
    <p class="max-w-48 text-sm text-ink-2 empty:hidden sm:text-right" role="status">{answer}</p>
  </div>
</article>
