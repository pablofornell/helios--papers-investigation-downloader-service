<script lang="ts">
  import ArrowDownToLine from '@lucide/svelte/icons/arrow-down-to-line';
  import History from '@lucide/svelte/icons/history';
  import KeyRound from '@lucide/svelte/icons/key-round';
  import Layers from '@lucide/svelte/icons/layers';
  import X from '@lucide/svelte/icons/x';
  import { untrack } from 'svelte';
  import BatchBar from '../lib/components/BatchBar.svelte';
  import CategoryPicker from '../lib/components/CategoryPicker.svelte';
  import EmptyState from '../lib/components/EmptyState.svelte';
  import ErrorState from '../lib/components/ErrorState.svelte';
  import FieldTag from '../lib/components/FieldTag.svelte';
  import FilterSelect from '../lib/components/FilterSelect.svelte';
  import FirstRun from '../lib/components/FirstRun.svelte';
  import PaperRow from '../lib/components/PaperRow.svelte';
  import ScholarPath from '../lib/components/ScholarPath.svelte';
  import ScholarRow from '../lib/components/ScholarRow.svelte';
  import SearchBox from '../lib/components/SearchBox.svelte';
  import SourceTabs from '../lib/components/SourceTabs.svelte';
  import FieldIndex from '../lib/components/FieldIndex.svelte';
  import Spinner from '../lib/components/Spinner.svelte';
  import Waiting from '../lib/components/Waiting.svelte';
  import YearFilter from '../lib/components/YearFilter.svelte';
  import type { SortKey } from '../lib/api/types';
  import { categoryName } from '../lib/arxiv';
  import { adder, itemOf } from '../lib/state/adder.svelte';
  import { live } from '../lib/state/live.svelte';
  import { recent } from '../lib/state/recent.svelte';
  import { href, router } from '../lib/state/router.svelte';
  import { arxiv, canSearch, readSearch, scholar, SCOPES, writeSearch, type Search } from '../lib/state/search.svelte';
  import { session } from '../lib/state/session.svelte';
  import { explain, S } from '../lib/strings';

  // The address is the search. The form changes the address, and the address starts the request: never a key press.
  const params = $derived(router.route.params);
  const isScholar = $derived(params.get('source') === 'scholar');
  const search = $derived(readSearch(params));
  const hasKey = $derived(session.settings?.scholar_key_set ?? false);
  const active = $derived(isScholar ? Boolean(search.text.trim()) && hasKey : canSearch(search));

  let text = $state('');
  let scope = $state<Search['scope']>('q');
  let picking = $state(false);
  let chosen = $state.raw<ReadonlySet<string>>(new Set());

  $effect(() => {
    text = search.text;
    scope = search.scope;
  });

  $effect(() => {
    const wanted = search;
    const onScholar = isScholar;
    const go = active;
    const target = location.hash;
    untrack(() => {
      chosen = new Set();
      if (!go) return;
      load(wanted, onScholar);
      recent.add({ target, label: label(wanted, onScholar) });
    });
  });

  function load(one: Search, onScholar: boolean, force = false) {
    if (onScholar) void scholar.load({ q: one.text.trim(), from: one.from, to: one.to }, force);
    else void arxiv.load(writeSearch(one), force);
  }
  /** The search of the address once more, whatever stands in the field now. */
  const again = () => load(search, isScholar, list.status !== 'loading');

  function label(one: Search, onScholar: boolean): string {
    const words = one.text.trim();
    const parts = [
      words && one.scope !== 'q' ? S.discover.inScope(S.discover.scopes[one.scope], words) : words,
      one.categories.length > 2 ? S.discover.categoriesCount(one.categories.length) : one.categories.map(categoryName).join(', '),
      one.from || one.to ? S.years.range(one.from || '…', one.to || '…') : '',
      onScholar ? S.discover.sources.scholar : '',
    ];
    return parts.filter(Boolean).join(' · ');
  }

  /** A change of a filter searches again, if there is something to search. The typed words go along. */
  function change(patch: Partial<Search>) {
    const next = { ...search, text, scope, ...patch };
    router.go(isScholar ? href.discover({ source: 'scholar', q: next.text.trim(), from: next.from, to: next.to }) : href.discover(writeSearch(next)));
  }
  const submit = () => {
    if (!text.trim() && !search.categories.length) return;
    const same = text.trim() === search.text.trim() && scope === search.scope;
    if (same && active) again();
    else change({});
  };
  const stop = () => {
    (isScholar ? scholar : arxiv).cancel();
  };

  const list = $derived(isScholar ? scholar : arxiv);
  const heading = $derived(
    !active ? S.discover.title : search.text.trim() ? S.discover.resultsFor(search.text.trim()) : S.discover.resultsIn(search.categories.map(categoryName).join(', ')),
  );
  const sorts = (['relevance', 'submitted', 'updated'] satisfies SortKey[]).map((value) => ({ value, label: S.discover.sorts[value] }));

  const scopes = SCOPES.map((value) => ({ value, label: S.discover.scopes[value] }));

  /* A paper that is already here cannot be chosen for a download again. */
  const free = $derived(arxiv.items.filter((paper) => !live.jobOf(paper)));
  const picked = $derived(arxiv.items.filter((paper) => chosen.has(paper.key)));
  function choose(keys: string[], on: boolean) {
    const next = new Set(chosen);
    for (const key of keys) if (on) next.add(key);
      else next.delete(key);
    chosen = next;
  }
  // A chosen paper that gets a job leaves the selection. It does not come back when the job is cancelled.
  $effect(() => {
    const gone = picked.filter((paper) => live.jobOf(paper)).map((paper) => paper.key);
    if (gone.length) untrack(() => choose(gone, false));
  });
  async function downloadChosen() {
    const keys = picked.map((paper) => paper.key);
    const result = await adder.add(picked.map((paper) => ({ key: paper.key, item: itemOf(paper) })));
    // What was not sent stays chosen for the next try.
    if (result) choose(keys.slice(0, result.sent), false);
  }
  const sending = $derived(picked.some((paper) => adder.pending.has(paper.key)));
</script>

{#if picking}
  <CategoryPicker chosen={search.categories} onclose={() => (picking = false)} onapply={(categories) => { picking = false; change({ categories }); }} />
{/if}

<div class="frame pt-7 pb-16 md:pt-9">
  <div class="mb-8 empty:hidden"><FirstRun /></div>

  <h1 tabindex="-1" class={active ? 'page-title [overflow-wrap:anywhere]' : 'title text-[2.125rem] leading-[1.15] tracking-tight text-balance sm:text-[2.75rem]'}>{heading}</h1>
  {#if !active}<p class="prose mt-2 max-w-xl text-lg leading-7 text-ink-2">{isScholar ? S.discover.introScholar : S.discover.intro}</p>{/if}

  <div class={['search', active ? 'mt-5' : 'mt-8']}>
    <SourceTabs source={isScholar ? 'scholar' : 'arxiv'} {text} from={search.from} to={search.to} />
    <SearchBox bind:text bind:scope source={isScholar ? 'scholar' : 'arxiv'} onsubmit={submit}>
      {#snippet filters()}
        {#if !isScholar}
          <button type="button" class="pill max-sm:w-full" data-active={search.categories.length ? true : undefined} aria-haspopup="dialog" onclick={() => (picking = true)}>
            <Layers size={15} class="text-ink-3" aria-hidden="true" /><span class="font-normal text-ink-3">{S.discover.fields}</span>
            <span class="min-w-0 truncate">{search.categories.length === 0 ? S.discover.anyField : search.categories.length === 1 ? categoryName(search.categories[0]!) : S.discover.categoriesCount(search.categories.length)}</span>
          </button>
        {/if}
        <YearFilter from={search.from} to={search.to} onchange={(from, to) => change({ from, to })} />
        {#if !isScholar}
          <FilterSelect label={S.discover.sort} value={search.sort} options={sorts} active={search.sort !== 'relevance'} onchange={(sort) => change({ sort })} />
          <FilterSelect class="sm:hidden" label={S.discover.scopeShort} value={scope} options={scopes} active={scope !== 'q'} onchange={(one) => (scope = one)} />
        {/if}
      {/snippet}
    </SearchBox>
  </div>

  {#if !active && isScholar && !hasKey}
    <ScholarPath {text} from={search.from} to={search.to} />
  {:else if !active}
    {#if !isScholar}<FieldIndex />{:else}
      <p class="well mt-5 flex items-start gap-3 px-4 py-3 text-ink-2"><KeyRound size={17} class="mt-0.5 shrink-0 text-ok" aria-hidden="true" /><span>{S.scholar.ready}{#if session.settings?.scholar_searches_left != null}{' '}<span class="nums">{S.scholar.left(session.settings.scholar_searches_left)}</span>{/if}</span></p>
    {/if}
    {#if recent.items.length}
      <section class="mt-10" aria-labelledby="recent-title">
        <div class="flex items-center justify-between gap-4"><h2 id="recent-title" class="label-caps">{S.discover.recent}</h2><button type="button" class="btn btn-ghost btn-sm -mr-2" onclick={() => recent.clear()}>{S.discover.recentClear}</button></div>
        <ul class="hairlines mt-1.5" data-testid="recent">
          {#each recent.items as entry (entry.target)}
            <li class="group flex items-center gap-3">
              <History size={15} class="shrink-0 text-ink-3" aria-hidden="true" />
              <a class="min-w-0 flex-1 truncate py-2.5 text-ink-2 hover:text-ink hover:underline hover:decoration-line-strong hover:underline-offset-3" href={entry.target}>{entry.label}</a>
              <button type="button" class="btn btn-ghost btn-icon btn-sm -mr-1.5 text-ink-3" aria-label={S.discover.recentRemove(entry.label)} onclick={() => recent.remove(entry.target)}><X size={15} aria-hidden="true" /></button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {:else}
    {#if !isScholar && search.categories.length > 1}
      <ul class="mt-3 flex flex-wrap gap-1.5 text-xs" aria-label={S.picker.chosen}>
        {#each search.categories as category (category)}
          <li><button type="button" class="chip" aria-label={S.picker.remove(categoryName(category))} onclick={() => change({ categories: search.categories.filter((one) => one !== category) })}><FieldTag {category} named /><X size={13} aria-hidden="true" /></button></li>
        {/each}
      </ul>
    {/if}

    <div class="mt-6">
      {#if list.status === 'loading'}
        <Waiting source={isScholar ? 'scholar' : 'arxiv'} oncancel={stop} />
      {:else if list.status === 'error' && list.error}
        <ErrorState error={list.error} onretry={again} />
      {:else if list.status === 'idle'}
        <EmptyState title={S.waiting.stoppedTitle} text={S.waiting.stoppedText}><button type="button" class="btn btn-primary" onclick={again}>{S.waiting.again}</button></EmptyState>
      {:else if !list.items.length}
        <EmptyState title={S.discover.emptyTitle} text={isScholar ? S.discover.emptyScholar : S.discover.emptyText}>
          {#if search.from || search.to || search.categories.length}<button type="button" class="btn" onclick={() => change({ from: '', to: '', categories: search.text.trim() ? [] : search.categories })}>{S.discover.noFilters}</button>{/if}
        </EmptyState>
      {:else}
        <div class="flex min-h-9 flex-wrap items-center justify-between gap-x-4 gap-y-1 border-b border-line-strong pb-1.5">
          <p class="nums text-sm text-ink-2" role="status">{list.total != null ? S.discover.shownOf(list.items.length, list.total) : S.discover.shown(list.items.length)}{#if isScholar && session.settings?.scholar_searches_left != null}{' '}{S.scholar.left(session.settings.scholar_searches_left)}{/if}</p>
          {#if !isScholar && free.length}
            <button type="button" class="btn btn-ghost btn-sm -mr-2" onclick={() => (chosen = chosen.size ? new Set() : new Set(free.map((paper) => paper.key)))}>{chosen.size ? S.batch.clear : S.discover.selectAll(free.length)}</button>
          {/if}
        </div>
        {#if isScholar}
          <ul class="divide-y divide-line" data-testid="results">{#each scholar.items as item (item)}<li><ScholarRow {item} /></li>{/each}</ul>
        {:else}
          <ul class="divide-y divide-line" data-testid="results">{#each arxiv.items as paper (paper.key)}<li><PaperRow {paper} byUpdate={search.sort === 'updated'} chosen={chosen.has(paper.key)} onchoose={(on) => choose([paper.key], on)} /></li>{/each}</ul>
        {/if}
        <div class="flex flex-col items-center gap-2 border-t border-line pt-7">
          {#if list.more === 'error' && list.moreError}<p class="text-danger" role="alert">{S.discover.moreFailed} {explain(list.moreError.code).title}.</p>{/if}
          {#if list.next != null}
            <button type="button" class="btn btn-lg" aria-disabled={list.more === 'loading'} onclick={() => list.loadMore()}>{#if list.more === 'loading'}<Spinner size={16} />{S.waiting.title[isScholar ? 'scholar' : 'arxiv']}{:else}{S.discover.loadMore}{/if}</button>
          {:else}<p class="text-sm text-ink-3">{list.total != null && list.total > 10_000 && !isScholar ? S.discover.endLimit : S.discover.end}</p>{/if}
        </div>
      {/if}
    </div>
    {#if !isScholar && picked.length}
      <BatchBar count={picked.length} onclear={() => (chosen = new Set())}>
        <button type="button" class="btn btn-primary" aria-disabled={sending} onclick={() => !sending && downloadChosen()}>{#if sending}<Spinner size={15} />{S.paper.adding}{:else}<ArrowDownToLine size={16} aria-hidden="true" />{S.batch.download(picked.length)}{/if}</button>
      </BatchBar>
    {/if}
  {/if}
</div>

<style>
  /* The current tab of a source is part of the search box, so it shows the focus of the field too. */
  .search:global(:has(form input[type='text']:focus-visible) .tab[aria-current='page']) {
    border-color: var(--focus);
    box-shadow: 0 0 0 3px color-mix(in oklab, var(--focus) 24%, transparent);
    clip-path: inset(-4px -4px 0 -4px);
  }
</style>
