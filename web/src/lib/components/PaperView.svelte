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
  import { categoryName } from '../arxiv';
  import { bibtexOf } from '../bibtex';
  import { copyText } from '../clipboard';
  import { bytes, day, fullDate } from '../format';
  import { fileName, hostOf, safeUrl } from '../paperref';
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
  import FieldTag from './FieldTag.svelte';
  import Signature from './Signature.svelte';

  // The whole index card of one paper. The notched edge at the top, then the call number, the title, the authors and
  // the fields; below the red rule, the abstract, and at its side the actions and the facts.
  let { paper, job, abstractFailed = false }: { paper: Paper; job: Job | null; abstractFailed?: boolean } = $props();

  const T = S.paper;
  const title = $derived(tex(paper.title));
  const ref = $derived(paper.arxiv_id ? `${paper.arxiv_id}${paper.version ? `v${paper.version}` : ''}` : null);
  const segments = $derived(signatureOf(paper).tabs.filter((one) => one.category));
  const done = $derived(job?.state === 'done' ? job : null);
  const older = $derived(done && paper.version && done.paper.version && done.paper.version < paper.version ? done.paper.version : null);
  const place = $derived(done ? placeOf(paper.key) : null);
  const page = $derived(safeUrl(paper.page_url));
  const pdf = $derived(safeUrl(paper.pdf_url));
  const doi = $derived(paper.doi ? `https://doi.org/${encodeURI(paper.doi)}` : null);
  const host = $derived(paper.source === 'arxiv' ? null : hostOf(paper.page_url ?? paper.pdf_url));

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
  <a class="link inline-flex max-w-full items-center gap-1" href={url} target="_blank" rel="noopener noreferrer"><span class="truncate">{text}</span><ExternalLink size={13} class="shrink-0 text-ink-3" aria-hidden="true" /><span class="sr-only"> {S.common.newTab}</span></a>
{/snippet}
{#snippet fact(name: string, value: string)}
  <div><dt class="label-caps">{name}</dt><dd class="nums mt-0.5 [overflow-wrap:anywhere]">{value}</dd></div>
{/snippet}

<article class="card relative" aria-labelledby="paper-title" data-testid="paper-page">
  <!-- The notched upper edge of the card. It repeats the fields, which are written below. -->
  <Signature {paper} direction="right" class="mx-5 h-3.5 w-[13.5rem] sm:mx-8" />

  <header class="card-rule px-5 pt-4 pb-6 sm:px-8 sm:pt-5 sm:pb-7">
    <div class="flex min-h-8 flex-wrap items-center gap-x-3 gap-y-1.5">
      {#if ref}
        <p class="flex items-center gap-0.5"><span class="sr-only">{T.arxivId} </span><span class="callno text-sm text-ink-2">{ref}</span><CopyButton text={ref} label={S.common.copyOf(T.arxivId)} /></p>
      {:else if host}
        <p class="callno text-sm text-ink-2">{host}</p>
      {/if}
      {#if paper.version}<span class="fact">{T.version(paper.version)}</span>{/if}
      {#if done}<span class="stamp-label sm:ml-auto">{older ? T.olderInLibrary(older) : T.inLibrary}</span>{/if}
    </div>
    <h1 id="paper-title" tabindex="-1" class="title mt-3 max-w-[48rem] text-[1.75rem] leading-[1.2] tracking-tight text-balance sm:text-[2.25rem]">{title}</h1>
    <p class="mt-3 max-w-[48rem] text-[1.0625rem] leading-7 text-ink-2"><Authors authors={paper.authors} first={14} /></p>
    {#if segments.length}
      <ul class="mt-4 flex flex-wrap gap-x-5 gap-y-1.5 text-sm" aria-label={T.categories}>
        {#each segments as segment (segment.category)}
          <li class="min-w-0"><a class="block rounded-tag hover:underline hover:decoration-line-strong hover:underline-offset-3" href={href.discover({ category: segment.category, sort: 'submitted' })}><FieldTag category={segment.category!} named /></a></li>
        {/each}
      </ul>
      {#if paper.categories.length > segments.length}<p class="mt-1.5 text-sm text-ink-3">{T.moreCategories(paper.categories.slice(segments.length).map((one) => `${categoryName(one)} (${one})`).join(', '))}</p>{/if}
    {/if}
  </header>

  <!-- On a narrow screen the actions come first, then the abstract, then the facts. -->
  <div class="grid lg:grid-cols-[minmax(0,1fr)_19rem]">
    <aside class="min-w-0 max-lg:contents lg:col-start-2 lg:row-start-1 lg:border-l lg:border-line" aria-label={T.actions}>
      <div class="min-w-0 px-5 pt-6 max-lg:order-1 sm:px-8 lg:px-6">
        <div class="space-y-2 sm:max-lg:max-w-sm">
          <DownloadButton id={paper.key} item={itemOf(paper)} {job} {title} version={paper.version} large primary />
          {#if place && place.page > 1}<p class="nums text-center text-sm text-ink-2">{T.place(place.page, place.pages)}</p>{/if}
          <div class="grid grid-cols-2 gap-2">
            <button type="button" class="btn" onclick={cite}>{#if copied}<Check size={16} class="text-ok" aria-hidden="true" />{S.common.copied}{:else}<Quote size={15} aria-hidden="true" />{T.bibtex}{/if}</button>
            {#if done}<a class="btn" href={api.pdfUrl(done.id)} download={fileName(done.path)}><FileDown size={16} aria-hidden="true" />{T.savePdf}</a>
            {:else if pdf}<a class="btn" href={pdf} target="_blank" rel="noopener noreferrer"><ExternalLink size={15} aria-hidden="true" />{T.onlinePdf}<span class="sr-only"> {S.common.newTab}</span></a>{/if}
          </div>
        </div>
        {#if job?.state === 'failed'}
          <p class="mt-4 flex gap-2 text-sm text-danger"><CircleAlert size={16} class="mt-0.5 shrink-0" aria-hidden="true" />{T.failedText}</p>
        {/if}
      </div>

      <div class="min-w-0 px-5 pt-6 pb-7 max-lg:order-3 max-lg:mt-2 max-lg:border-t max-lg:border-line sm:px-8 lg:px-6">
        <dl class="space-y-3.5">
          {#if paper.published}{@render fact(T.submitted, day(paper.published))}{:else}{@render fact(T.year, paper.year ? String(paper.year) : T.noYear)}{/if}
          {#if paper.updated && paper.version && paper.version > 1}{@render fact(T.updated, day(paper.updated))}{/if}
          {#if doi}<div><dt class="label-caps">{T.doi}</dt><dd class="mt-0.5">{@render out(doi, paper.doi!)}</dd></div>{/if}
          {#if paper.journal_ref}<div><dt class="label-caps">{T.journal}</dt><dd class="mt-0.5 text-ink-2">{tex(paper.journal_ref)}</dd></div>{/if}
          <div>
            <dt class="label-caps">{T.links}</dt>
            <dd class="mt-1 flex flex-col items-start gap-1">
              {#if page}{@render out(page, paper.source === 'arxiv' ? T.arxivPage : T.sourcePage)}{/if}
              {@render out(scholarUrl({ q: paper.title }), T.scholarPage)}
            </dd>
          </div>
        </dl>

        {#if done}
          <section class="well mt-6 p-4" aria-labelledby="file-title">
            <h2 id="file-title" class="label-caps text-ink-2">{T.fileTitle}</h2>
            <dl class="mt-3 space-y-3" data-testid="file-facts">
              {@render fact(T.downloaded, fullDate(done.finished_at))}
              {@render fact(T.size, bytes(done.total_bytes ?? done.done_bytes))}
              {#if done.verified}
                <div><dt class="label-caps">{T.check}</dt><dd class="mt-0.5 flex gap-1.5"><Check size={15} class="mt-1 shrink-0 text-ok" aria-hidden="true" /><span>{T.checks[done.verified].title}<span class="block text-sm text-ink-3">{T.checks[done.verified].text}</span></span></dd></div>
              {/if}
              {#if done.path}<div><dt class="label-caps">{T.file}</dt><dd class="flex items-start gap-1"><span class="callno min-w-0 pt-1.5 text-xs leading-5 text-ink-2">{done.path}</span><CopyButton text={done.path} label={S.common.copyOf(T.filePath)} /></dd></div>{/if}
              {#if done.sha256}<div><dt class="label-caps">{T.sha}</dt><dd class="flex items-center gap-1"><span class="min-w-0 truncate font-mono text-xs text-ink-2">{done.sha256}</span><CopyButton text={done.sha256} label={S.common.copyOf(T.sha)} /></dd></div>{/if}
            </dl>
          </section>
          <button type="button" class="btn btn-ghost btn-sm mt-3 -ml-2 text-ink-3" onclick={remove}><Trash2 size={15} aria-hidden="true" />{S.library.remove}</button>
        {/if}
      </div>
    </aside>

    <section class="min-w-0 px-5 pt-7 pb-8 max-lg:order-2 sm:px-8 lg:col-start-1 lg:row-start-1 lg:pt-6" aria-labelledby="abstract-title">
      <h2 id="abstract-title" class="label-caps">{T.abstract}</h2>
      {#if paper.abstract}
        <p class="prose mt-2.5 max-w-[40rem] text-[1.125rem] leading-[1.85rem]">{tex(paper.abstract)}</p>
      {:else}
        <p class="mt-2.5 text-ink-3">{abstractFailed ? T.abstractFailed : T.noAbstract}</p>
      {/if}
      {#if paper.comment}<p class="mt-6 max-w-[40rem] border-t border-line pt-3 text-sm text-ink-2"><span class="label-caps mr-1.5">{T.comment}</span>{tex(paper.comment)}</p>{/if}
    </section>
  </div>
</article>
