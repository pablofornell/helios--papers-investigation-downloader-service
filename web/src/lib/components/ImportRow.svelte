<script lang="ts">
  import Ban from '@lucide/svelte/icons/ban';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import CircleDashed from '@lucide/svelte/icons/circle-dashed';
  import FileCheck from '@lucide/svelte/icons/file-check';
  import Link from '@lucide/svelte/icons/link';
  import { arxivId, hostOf, safeUrl } from '../paperref';
  import { jobOfRow, type Row } from '../state/importer.svelte';
  import { href } from '../state/router.svelte';
  import { scholarUrl } from '../state/search.svelte';
  import { explain, S } from '../strings';
  import { tex } from '../tex';
  import Spinner from './Spinner.svelte';

  let { row = $bindable() }: { row: Row } = $props();
  const T = S.import;
  const job = $derived(jobOfRow(row));
  const isPdf = $derived(!row.entry.arxiv_id && Boolean(row.entry.pdf_url));
  /** A PDF link alone has no title, and the file needs one for its name. */
  const asks = $derived(!row.entry.title && isPdf && row.state === 'ready' && !job);
  const name = $derived(tex(row.title) || row.entry.arxiv_id || row.entry.input);
  const bad = $derived(row.state === 'refused' && row.problem ? explain(row.problem) : null);
  const status = $derived(
    row.state === 'looking' ? T.states.looking
    : job ? (job.state === 'done' ? T.states.library : job.state === 'failed' ? T.states.failed : T.states.queued)
    : bad ? bad.title
    : row.state === 'added' ? T.states.queued
    : row.state === 'ready' ? (row.found ? T.states.found(row.entry.arxiv_id!) : row.entry.arxiv_id ? T.states.arxiv(row.entry.arxiv_id) : T.states.pdf(hostOf(row.entry.pdf_url!)))
    : row.state === 'none' ? T.states.none
    : T.states.missing,
  );
  const link = $derived(job ? (job.state === 'done' ? href.job(job.id) : href.downloads(job.id)) : row.entry.arxiv_id && arxivId(row.entry.arxiv_id) ? href.paper(row.entry.arxiv_id) : null);
  const can = $derived(row.state === 'ready' && !job);
</script>

<li class="grid grid-cols-[1.25rem_minmax(0,1fr)] gap-x-3.5 gap-y-1 py-3.5" data-testid="import-row" data-state={job ? 'here' : row.state}>
  <input type="checkbox" class="mt-1 size-4.5" bind:checked={row.chosen} disabled={!can} aria-label={T.choose(name)} />
  <div class="min-w-0">
    {#if asks}
      <label class="block text-sm font-medium" for="title-{row.id}">{T.titleLabel}</label>
      <input id="title-{row.id}" class="input title mt-1 max-w-xl" bind:value={row.title} maxlength={300} placeholder={T.titlePlaceholder} aria-describedby="title-hint-{row.id}" />
      <p id="title-hint-{row.id}" class="mt-1 text-sm text-ink-3">{T.titleHint}</p>
    {:else}
      <p class="title text-[1.0625rem] leading-6">{#if link}<a class="hover:underline" href={link}>{name}</a>{:else}{name}{/if}</p>
    {/if}
    <p class="text-sm text-ink-2 empty:hidden">{[row.entry.authors.slice(0, 4).map(tex).join('; ') + (row.entry.authors.length > 4 ? ` ${S.paper.moreAuthors(row.entry.authors.length - 4)}` : ''), row.entry.year].filter(Boolean).join(' · ')}</p>
    <p class={['mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-sm', bad ? 'text-danger' : job || row.state === 'added' ? 'text-ok' : row.state === 'ready' ? 'text-ink' : 'text-ink-2']} data-testid="row-state">
      {#if row.state === 'looking'}<Spinner size={15} />{:else if bad}<Ban size={15} aria-hidden="true" />{:else if job || row.state === 'added'}<CircleCheck size={15} aria-hidden="true" />{:else if row.state === 'ready'}{#if isPdf}<Link size={15} aria-hidden="true" />{:else}<FileCheck size={15} aria-hidden="true" />{/if}{:else}<CircleDashed size={15} aria-hidden="true" />{/if}
      <span class="font-medium">{status}</span>
      {#if row.state === 'none' && row.title}
        <a class="link" href={scholarUrl({ q: row.title })} target="_blank" rel="noopener noreferrer">{T.onScholar}<span class="sr-only"> {S.common.newTab}</span></a>
        {#if safeUrl(row.entry.page_url)}<a class="link" href={safeUrl(row.entry.page_url)} target="_blank" rel="noopener noreferrer">{hostOf(row.entry.page_url!)}<span class="sr-only"> {S.common.newTab}</span></a>{/if}
      {/if}
      {#if bad}<span class="text-ink-2">{bad.text}</span>{/if}
    </p>
  </div>
</li>
