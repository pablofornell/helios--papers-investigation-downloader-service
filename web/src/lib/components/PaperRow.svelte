<script lang="ts">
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

  // One result, as an index card in a drawer: the notched edge and the call number above, the title, the authors, the
  // fields and the start of the abstract. The actions stand apart at the right, and keep their size in every state.
  let { paper, chosen, onchoose, byUpdate = false }: { paper: Paper; chosen: boolean; onchoose: (on: boolean) => void; byUpdate?: boolean } = $props();

  let open = $state(false);
  const id = $props.id();
  const title = $derived(tex(paper.title));
  const job = $derived(live.jobOf(paper));
  const ref = $derived(`${paper.arxiv_id}${paper.version ? `v${paper.version}` : ''}`);
  const others = $derived(paper.categories.filter((one) => one !== paper.primary_category));
  const kept = $derived(job?.state === 'done' ? job : null);
  const date = $derived(byUpdate && paper.updated ? S.paper.updatedOn(day(paper.updated)) : day(paper.published));
</script>

<article class="grid gap-x-8 gap-y-3 py-5 sm:grid-cols-[minmax(0,1fr)_auto]" aria-labelledby="{id}-title" data-testid="paper">
  <div class="min-w-0">
    <p class="flex min-h-6 flex-wrap items-center gap-x-3 gap-y-1">
      <span class="callno text-ink-2">{ref}</span>
      <Signature {paper} direction="right" class="h-2.5 w-[8.25rem]" />
      <span class="nums text-xs text-ink-3">{date}</span>
      {#if kept}<span class="stamp-label">{paper.version && kept.paper.version && kept.paper.version < paper.version ? S.paper.olderInLibrary(kept.paper.version) : S.paper.inLibrary}</span>{/if}
    </p>
    <h3 id="{id}-title" class="title mt-1.5 text-[1.1875rem] leading-[1.55rem] text-pretty"><a class="hover:underline hover:decoration-line-strong hover:decoration-2 hover:underline-offset-3" href={href.paper(ref)}>{title}</a></h3>
    <p class="mt-1 text-sm text-ink-2"><Authors authors={paper.authors} first={5} /></p>
    {#if paper.primary_category}
      <p class="mt-2 flex flex-wrap items-center gap-x-3.5 gap-y-1 text-xs">
        <FieldTag category={paper.primary_category} named />
        {#each others.slice(0, 4) as category (category)}<FieldTag {category} class="text-ink-3 max-sm:hidden" />{/each}
        {#if others.length > 4}<span class="nums text-ink-3 max-sm:hidden">+{others.length - 4}</span>{/if}
      </p>
    {/if}
    {#if paper.abstract}
      <p id="{id}-abstract" class={['prose mt-2.5 max-w-[44rem] text-ink-2', !open && 'line-clamp-2']}>{tex(paper.abstract)}</p>
      <button type="button" class="mt-1 text-sm font-semibold text-ink-2 underline decoration-line-strong underline-offset-3 hover:text-ink hover:decoration-stamp" aria-expanded={open} aria-controls="{id}-abstract" aria-label={open ? S.discover.lessOf(title) : S.discover.moreOf(title)} onclick={() => (open = !open)}>{open ? S.discover.less : S.discover.more}</button>
    {/if}
  </div>
  <!-- The actions: on a phone below the card, at its right. -->
  <div class="flex items-center justify-end gap-1 sm:items-start sm:pt-6">
    <DownloadButton id={paper.key} item={itemOf(paper)} {job} {title} version={paper.version} class="w-[8.75rem]" />
    <label class="flex size-9 shrink-0 items-center justify-center rounded-ctl hover:bg-raised" title={S.discover.select}>
      <input type="checkbox" class="size-4.5" checked={chosen} disabled={Boolean(job)} aria-label={S.discover.selectOf(title)} onchange={(event) => onchoose(event.currentTarget.checked)} />
    </label>
  </div>
</article>
