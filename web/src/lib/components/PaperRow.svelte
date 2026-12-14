<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import type { Paper } from '../api/types';
  import { day } from '../format';
  import { itemOf } from '../state/adder.svelte';
  import { live } from '../state/live.svelte';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';
  import { tex } from '../tex';
  import Authors from './Authors.svelte';
  import DownloadButton from './DownloadButton.svelte';
  import FieldTag from './FieldTag.svelte';
  import Signature from './Signature.svelte';

  let { paper, chosen, onchoose, byUpdate = false }: { paper: Paper; chosen: boolean; onchoose: (on: boolean) => void; byUpdate?: boolean } = $props();

  let open = $state(false);
  const id = $props.id();
  const title = $derived(tex(paper.title));
  const job = $derived(live.jobOf(paper));
  const ref = $derived(`${paper.arxiv_id}${paper.version ? `v${paper.version}` : ''}`);
  const others = $derived(paper.categories.filter((one) => one !== paper.primary_category));
  const kept = $derived(job?.state === 'done' ? job : null);
</script>

<article class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 py-5 sm:gap-x-5" aria-labelledby="{id}-title" data-testid="paper">
  <Signature {paper} class="row-span-2 w-2.5 self-stretch sm:row-span-1 sm:w-3.5" />
  <div class="grid min-w-0 gap-x-6 gap-y-2 sm:grid-cols-[minmax(0,1fr)_auto]">
    <div class="min-w-0">
      <h3 id="{id}-title" class="title text-[1.1875rem] leading-[1.55rem]"><a class="hover:underline hover:decoration-line-strong hover:decoration-2 hover:underline-offset-3" href={href.paper(ref)}>{title}</a></h3>
      <p class="mt-1 text-sm text-ink-2"><Authors authors={paper.authors} first={5} /></p>
      <p class="nums mt-1.5 flex flex-wrap items-center gap-x-3.5 gap-y-1 text-sm text-ink-3">
        <span>{byUpdate && paper.updated ? S.paper.updatedOn(day(paper.updated)) : day(paper.published)}</span>
        {#if paper.primary_category}<FieldTag category={paper.primary_category} named />{/if}
        {#each others.slice(0, 4) as category (category)}<FieldTag {category} class="max-sm:hidden" />{/each}
        {#if others.length > 4}<span class="max-sm:hidden">+{others.length - 4}</span>{/if}
        {#if kept}<span class="inline-flex items-center gap-1 font-semibold text-ok"><CircleCheck size={14} aria-hidden="true" />{paper.version && kept.paper.version && kept.paper.version < paper.version ? S.paper.olderInLibrary(kept.paper.version) : S.paper.inLibrary}</span>{/if}
      </p>
    </div>
    <div class="flex items-center gap-3 sm:flex-row-reverse sm:items-start sm:justify-self-end">
      <label class="order-last flex size-9 shrink-0 items-center justify-center rounded-ctl hover:bg-raised max-sm:ml-auto sm:order-first" title={S.discover.select}>
        <input type="checkbox" class="size-4.5" checked={chosen} disabled={Boolean(job)} aria-label={S.discover.selectOf(title)} onchange={(event) => onchoose(event.currentTarget.checked)} />
      </label>
      <DownloadButton id={paper.key} item={itemOf(paper)} {job} {title} version={paper.version} />
    </div>
    {#if paper.abstract}
      <div class="sm:col-span-2">
        <p id="{id}-abstract" class={['prose max-w-[46rem] text-ink-2', !open && 'line-clamp-2']}>{tex(paper.abstract)}</p>
        <button type="button" class="mt-1 text-sm font-semibold text-ink-2 underline decoration-line-strong underline-offset-3 hover:text-ink" aria-expanded={open} aria-controls="{id}-abstract" aria-label={open ? S.discover.lessOf(title) : S.discover.moreOf(title)} onclick={() => (open = !open)}>{open ? S.discover.less : S.discover.more}</button>
      </div>
    {/if}
  </div>
</article>
