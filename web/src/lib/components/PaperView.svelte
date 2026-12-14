<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import ExternalLink from '@lucide/svelte/icons/external-link';
  import FileDown from '@lucide/svelte/icons/file-down';
  import Quote from '@lucide/svelte/icons/quote';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { copyBibtex, removeFromLibrary } from '../actions';
  import { api } from '../api/client';
  import type { Job, Paper } from '../api/types';
  import { categoryName, fieldOf } from '../arxiv';
  import { bibtexOf } from '../bibtex';
  import { copyText } from '../clipboard';
  import { bytes, day, fullDate } from '../format';
  import { fileName, safeUrl } from '../paperref';
  import { placeOf } from '../reading';
  import { signatureOf } from '../signature';
  import { itemOf } from '../state/adder.svelte';
  import { href, router } from '../state/router.svelte';
  import { scholarUrl } from '../state/search.svelte';
  import { S } from '../strings';
  import { tex } from '../tex';
  import Authors from './Authors.svelte';
  import CopyButton from './CopyButton.svelte';
  import DownloadButton from './DownloadButton.svelte';
  import Signature from './Signature.svelte';

  let { paper, job, abstractFailed = false }: { paper: Paper; job: Job | null; abstractFailed?: boolean } = $props();

  const T = S.paper;
  const title = $derived(tex(paper.title));
  const ref = $derived(paper.arxiv_id ? `${paper.arxiv_id}${paper.version ? `v${paper.version}` : ''}` : null);
  const segments = $derived(signatureOf(paper).segments.filter((one) => one.category));
  const done = $derived(job?.state === 'done' ? job : null);
  const place = $derived(done ? placeOf(paper.key) : null);
  const page = $derived(safeUrl(paper.page_url));
  const pdf = $derived(safeUrl(paper.pdf_url));
  const doi = $derived(paper.doi ? `https://doi.org/${encodeURI(paper.doi)}` : null);

  let copied = $state(false);
  async function cite() {
    // The server writes the BibTeX of its own papers, so it is the same as the file beside the PDF.
    const ok = job ? await copyBibtex([job]) : await copyText(bibtexOf(paper));
    if (!ok) return;
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
  async function remove() {
    if (done && (await removeFromLibrary([done]))) router.go(href.library());
  }
</script>

{#snippet out(url: string, text: string)}
  <a class="link inline-flex max-w-full items-center gap-1" href={url} target="_blank" rel="noopener noreferrer"><span class="truncate">{text}</span><ExternalLink size={13} class="shrink-0" aria-hidden="true" /><span class="sr-only"> {S.common.newTab}</span></a>
{/snippet}
{#snippet fact(name: string, value: string)}
  <div><dt class="eyebrow">{name}</dt><dd class="nums [overflow-wrap:anywhere]">{value}</dd></div>
{/snippet}

<article aria-labelledby="paper-title" data-testid="paper-page">
  <!-- The signature, large: its parts are the categories, so the names stand below in the same order. -->
  <Signature {paper} direction="right" class="h-10 w-full sm:h-14" />
  {#if segments.length}
    <ul class="mt-2 flex flex-wrap gap-x-6 gap-y-1 text-sm" aria-label={T.categories}>
      {#each segments as segment (segment.category)}
        <li class="min-w-0">
          <a class={['block truncate hover:underline', fieldOf(segment.category) ? 'hued' : 'hued-none']} style:--h={fieldOf(segment.category)?.hue} href={href.discover({ category: segment.category, sort: 'submitted' })} title={categoryName(segment.category!)}><span class="mark" aria-hidden="true"></span>{categoryName(segment.category!)} <span class="text-ink-3">{segment.category}</span></a>
        </li>
      {/each}
    </ul>
    {#if paper.categories.length > segments.length}<p class="mt-1 text-sm text-ink-3">{T.moreCategories(paper.categories.slice(segments.length).join(', '))}</p>{/if}
  {/if}

  <!-- On a narrow screen the actions stand between the title and the abstract, and the facts come last. -->
  <div class="mt-7 grid gap-x-14 gap-y-7 lg:grid-cols-[minmax(0,1fr)_17rem] lg:grid-rows-[auto_1fr]">
    <div class="min-w-0">
      <h1 id="paper-title" tabindex="-1" class="title text-[1.75rem] leading-[1.22] tracking-tight text-balance sm:text-[2.25rem]">{title}</h1>
      <p class="mt-3 text-[1.0625rem] leading-7 text-ink-2"><Authors authors={paper.authors} first={14} /></p>
      <p class="nums mt-2 text-sm text-ink-3">
        {paper.published ? day(paper.published) : (paper.year ?? T.noYear)}{#if paper.version}<span class="mx-2" aria-hidden="true">·</span>{T.version(paper.version)}{#if paper.updated && paper.version > 1}, {day(paper.updated)}{/if}{/if}
      </p>
    </div>

    <aside class="min-w-0 max-lg:contents lg:col-start-2 lg:row-span-2 lg:row-start-1" aria-label={T.actions}>
      <div class="min-w-0 space-y-2 max-lg:order-1 sm:max-lg:max-w-sm">
        <DownloadButton id={paper.key} item={itemOf(paper)} {job} {title} version={paper.version} large primary />
        {#if place && place.page > 1}<p class="nums text-center text-sm text-ink-2">{T.place(place.page, place.pages)}</p>{/if}
        <div class="grid grid-cols-2 gap-2">
          <button type="button" class="btn" onclick={cite}>{#if copied}<Check size={16} class="text-ok" aria-hidden="true" />{S.common.copied}{:else}<Quote size={15} aria-hidden="true" />{T.bibtex}{/if}</button>
          {#if done}<a class="btn" href={api.pdfUrl(done.id)} download={fileName(done.path)}><FileDown size={16} aria-hidden="true" />{T.savePdf}</a>
          {:else if pdf}<a class="btn" href={pdf} target="_blank" rel="noopener noreferrer"><ExternalLink size={15} aria-hidden="true" />{T.onlinePdf}<span class="sr-only"> {S.common.newTab}</span></a>{/if}
        </div>
      </div>

      <div class="min-w-0 max-lg:order-3">
        <dl class="space-y-3 border-t border-line pt-4 lg:mt-6">
          {#if ref}
            <div><dt class="eyebrow">{T.arxivId}</dt><dd class="nums flex items-center gap-1">{ref}<CopyButton text={ref} label={S.common.copyOf(T.arxivId)} /></dd></div>
          {/if}
          {#if doi}<div><dt class="eyebrow">{T.doi}</dt><dd>{@render out(doi, paper.doi!)}</dd></div>{/if}
          <div>
            <dt class="eyebrow">{T.links}</dt>
            <dd class="flex flex-col items-start gap-1">
              {#if page}{@render out(page, paper.source === 'arxiv' ? T.arxivPage : T.sourcePage)}{/if}
              {@render out(scholarUrl({ q: paper.title }), T.scholarPage)}
            </dd>
          </div>
        </dl>

        {#if done}
          <dl class="mt-5 space-y-3 border-t border-line pt-4" data-testid="file-facts">
            {@render fact(T.downloaded, fullDate(done.finished_at))}
            {@render fact(T.size, bytes(done.total_bytes ?? done.done_bytes))}
            {#if done.verified}
              <div><dt class="eyebrow">{T.check}</dt><dd>{T.checks[done.verified].title}<span class="block text-sm text-ink-3">{T.checks[done.verified].text}</span></dd></div>
            {/if}
            {#if done.path}<div><dt class="eyebrow">{T.file}</dt><dd class="flex items-start gap-1"><span class="min-w-0 pt-1 font-mono text-xs leading-5 [overflow-wrap:anywhere]">{done.path}</span><CopyButton text={done.path} label={S.common.copyOf(T.filePath)} /></dd></div>{/if}
            {#if done.sha256}<div><dt class="eyebrow">{T.sha}</dt><dd class="flex items-center gap-1"><span class="min-w-0 truncate font-mono text-xs">{done.sha256}</span><CopyButton text={done.sha256} label={S.common.copyOf(T.sha)} /></dd></div>{/if}
          </dl>
          <button type="button" class="btn btn-ghost btn-sm mt-4 -ml-2" onclick={remove}><Trash2 size={15} aria-hidden="true" />{S.library.remove}</button>
        {:else if job?.state === 'failed'}
          <p class="mt-5 flex gap-2 border-t border-line pt-4 text-danger"><CircleAlert size={17} class="mt-0.5 shrink-0" aria-hidden="true" />{T.failedText}</p>
        {/if}
      </div>
    </aside>

    <div class="min-w-0 max-lg:order-2">
      <h2 class="section-title">{T.abstract}</h2>
      {#if paper.abstract}
        <p class="prose mt-2 max-w-[42rem] text-[1.125rem] leading-[1.85rem]">{tex(paper.abstract)}</p>
      {:else}
        <p class="mt-2 text-ink-3">{abstractFailed ? T.abstractFailed : T.noAbstract}</p>
      {/if}
      {#if paper.comment}<p class="mt-6 max-w-[42rem] border-t border-line pt-3 text-ink-2"><span class="font-semibold text-ink">{T.comment}</span> {tex(paper.comment)}</p>{/if}
      {#if paper.journal_ref}<p class={['max-w-[42rem] text-ink-2', paper.comment ? 'mt-2' : 'mt-6 border-t border-line pt-3']}><span class="font-semibold text-ink">{T.journal}</span> {tex(paper.journal_ref)}</p>{/if}
    </div>
  </div>
</article>

<style>
  .mark {
    display: inline-block;
    width: 0.5rem;
    height: 0.5rem;
    margin-right: 0.4rem;
    border-radius: 1px;
    background: var(--hued-solid);
    forced-color-adjust: none;
  }
</style>
