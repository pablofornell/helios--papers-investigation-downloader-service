<script lang="ts">
  import ChartColumn from '@lucide/svelte/icons/chart-column';
  import List from '@lucide/svelte/icons/list';
  import Quote from '@lucide/svelte/icons/quote';
  import Rows3 from '@lucide/svelte/icons/rows-3';
  import Search from '@lucide/svelte/icons/search';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import X from '@lucide/svelte/icons/x';
  import { untrack } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { exportBibtex, removeFromLibrary } from '../lib/actions';
  import type { Job } from '../lib/api/types';
  import BatchBar from '../lib/components/BatchBar.svelte';
  import EmptyState from '../lib/components/EmptyState.svelte';
  import ErrorState from '../lib/components/ErrorState.svelte';
  import FilterSelect from '../lib/components/FilterSelect.svelte';
  import FirstRun from '../lib/components/FirstRun.svelte';
  import LibraryRow from '../lib/components/LibraryRow.svelte';
  import Overview from '../lib/components/Overview.svelte';
  import Spinner from '../lib/components/Spinner.svelte';
  import VirtualList from '../lib/components/VirtualList.svelte';
  import YearFilter from '../lib/components/YearFilter.svelte';
  import { bytes } from '../lib/format';
  import { readFilter, SORTS, viewOf, writeFilter, type Filter } from '../lib/library';
  import { places } from '../lib/reading';
  import { stableKey } from '../lib/signature';
  import { live } from '../lib/state/live.svelte';
  import { href, router } from '../lib/state/router.svelte';
  import { S } from '../lib/strings';

  const T = S.library;
  const KEY = 'pids.library';

  function remembered(): { table: boolean; overview: boolean } {
    try {
      const value = JSON.parse(localStorage.getItem(KEY) ?? '{}') as { table?: unknown; overview?: unknown };
      return { table: value?.table === true, overview: value?.overview !== false };
    } catch {
      return { table: false, overview: true };
    }
  }
  const start = remembered();
  let table = $state(start.table);
  let overview = $state(start.overview);
  function look(next: { table?: boolean; overview?: boolean }) {
    table = next.table ?? table;
    overview = next.overview ?? overview;
    try {
      localStorage.setItem(KEY, JSON.stringify({ table, overview }));
    } catch {
      // It works until the page closes.
    }
  }

  const filter = $derived(readFilter(router.route.params));
  const view = $derived(viewOf(live.done, filter));
  const list = $derived(view.list);
  const filtered = $derived(Boolean(filter.q.trim() || filter.field || filter.from || filter.to || filter.source));
  const size = $derived(bytes(live.done.reduce((sum, job) => sum + (job.total_bytes ?? job.done_bytes), 0)));
  const read = untrack(() => places());

  // Filters replace the address: Back leaves the library, it does not undo each letter.
  const change = (patch: Partial<Filter>) => router.replace(href.library(writeFilter({ ...filter, ...patch })));
  const reset = () => change({ q: '', field: '', from: '', to: '', source: '' });

  let chosen = $state.raw<ReadonlySet<string>>(new Set());
  let anchor = '';
  const picked = $derived(chosen.size ? live.done.filter((job) => chosen.has(job.id)) : []);
  const all = $derived(list.length > 0 && list.every((job) => chosen.has(job.id)));

  function choose(job: Job, on: boolean, range: boolean) {
    const next = new Set(chosen);
    const [a, b] = [list.findIndex((one) => one.id === anchor), list.indexOf(job)];
    const row = range && a >= 0 ? list.slice(Math.min(a, b), Math.max(a, b) + 1) : [job];
    for (const one of row) if (on) next.add(one.id);
      else next.delete(one.id);
    anchor = job.id;
    chosen = next;
  }
  function chooseAll(on: boolean) {
    const next = new Set(chosen);
    for (const job of list) if (on) next.add(job.id);
      else next.delete(job.id);
    chosen = next;
  }

  let exporting = $state(false);
  async function save(jobs: Job[]) {
    if (exporting) return;
    exporting = true;
    await exportBibtex(jobs);
    exporting = false;
  }
  async function remove() {
    if (await removeFromLibrary(picked)) chosen = new Set();
  }

  /* One height for all rows. It follows the text size of the browser. */
  const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
  const wide = new MediaQuery('width >= 40rem', true);
  const height = $derived(Math.round(rem * (table ? 2.75 : wide.current ? 6.125 : 7.5)));

  const fields = $derived([
    { value: '', label: T.anyField },
    ...view.fields.map((bar) => ({ value: bar.id, label: bar.field?.name ?? T.noField })),
  ]);
  const sources = (['', 'arxiv', 'web'] as const).map((value) => ({ value, label: T.sources[value] }));
  const sorts = SORTS.map((value) => ({ value, label: T.sorts[value] }));
</script>

<div class="frame pt-7 pb-16 md:pt-9">
  <div class="flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
    <div>
      <h1 tabindex="-1" class="page-title">{T.title}</h1>
      {#if live.done.length}<p class="nums mt-0.5 text-ink-2" data-testid="library-intro">{T.intro(live.done.length, size)}</p>{/if}
    </div>
    {#if live.done.length}
      <div class="flex gap-2">
        <button type="button" class="btn btn-ghost" aria-expanded={overview} aria-controls="library-overview" onclick={() => look({ overview: !overview })}><ChartColumn size={16} aria-hidden="true" />{overview ? T.hideOverview : T.overview}</button>
        <button type="button" class="btn" aria-disabled={exporting || !list.length} aria-label={T.exportAll(list.length)} onclick={() => list.length && save(list)}>{#if exporting}<Spinner size={15} />{T.exporting}{:else}<Quote size={15} aria-hidden="true" />{T.export}{/if}</button>
      </div>
    {/if}
  </div>
  <div class="mt-5 empty:hidden"><FirstRun /></div>

  {#if !live.loaded && live.error}
    <ErrorState error={live.error} onretry={() => live.refresh()} />
  {:else if !live.loaded}
    <div class="mt-6" role="status" aria-label={S.common.loading} data-testid="skeletons">
      <div class="skeleton h-48 rounded-card"></div>
      <div class="skeleton mt-7 h-9"></div>
      <div class="mt-4 space-y-3">{#each [1, 2, 3, 4] as i (i)}<div class="skeleton h-20"></div>{/each}</div>
    </div>
  {:else if !live.done.length}
    <EmptyState title={T.emptyTitle} text={T.emptyText}><a class="btn btn-primary" href={href.discover()}>{T.toDiscover}</a></EmptyState>
  {:else}
    <div id="library-overview" class="empty:hidden">{#if overview}<div class="mt-6"><Overview {view} {filter} onchange={change} /></div>{/if}</div>

    <div class="sticky top-14 z-10 mt-6 bg-bg pt-3 md:top-0">
      <div class="flex flex-wrap items-center gap-2">
        <div class="relative min-w-0 flex-1 basis-52">
          <Search size={17} class="pointer-events-none absolute top-2.5 left-3 text-ink-3" aria-hidden="true" />
          <input type="text" enterkeyhint="search" class="input min-h-9! py-1! pr-9 pl-9" value={filter.q} oninput={(event) => change({ q: event.currentTarget.value })} placeholder={T.searchPlaceholder} aria-label={T.search} autocomplete="off" autocapitalize="off" spellcheck="false" />
          {#if filter.q}<button type="button" class="btn btn-ghost btn-icon btn-sm absolute top-0.5 right-0.5" aria-label={T.clearSearch} onclick={() => change({ q: '' })}><X size={15} aria-hidden="true" /></button>{/if}
        </div>
        <div class="grid grid-cols-2 items-center gap-2 max-sm:w-full sm:flex sm:flex-wrap">
          <FilterSelect fit label={T.field} value={filter.field} options={fields} active={Boolean(filter.field)} onchange={(field) => change({ field })} />
          <YearFilter from={filter.from} to={filter.to} onchange={(from, to) => change({ from, to })} />
          <FilterSelect fit label={T.source} value={filter.source} options={sources} active={Boolean(filter.source)} onchange={(source) => change({ source })} />
          <FilterSelect fit label={T.sort} value={filter.sort} options={sorts} active={false} onchange={(sort) => change({ sort })} />
        </div>
      </div>
      <div class="mt-2 flex min-h-11 items-center gap-2 border-b sm:gap-3 border-line-strong pb-2">
        {#if list.length}<label class="flex items-center gap-2.5 pl-2 text-sm font-medium whitespace-nowrap"><input type="checkbox" class="size-4.5" checked={all} indeterminate={!all && list.some((job) => chosen.has(job.id))} onchange={(event) => chooseAll(event.currentTarget.checked)} /><span class="max-sm:sr-only">{T.selectShown(list.length)}</span></label>{/if}
        <p class="nums ml-auto text-sm whitespace-nowrap text-ink-2" role="status" data-testid="library-count">{T.shown(list.length, live.done.length)}</p>
        {#if filtered}<button type="button" class="btn btn-ghost btn-sm" aria-label={T.reset} title={T.reset} onclick={reset}><X size={15} aria-hidden="true" /><span class="max-sm:hidden">{T.reset}</span></button>{/if}
        <div class="segmented view shrink-0" role="group" aria-label={T.view}>
          {#each [{ on: !table, label: T.views.list, icon: Rows3, value: false }, { on: table, label: T.views.table, icon: List, value: true }] as mode (mode.label)}
            {@const Icon = mode.icon}
            <button type="button" aria-pressed={mode.on} aria-label={mode.label} title={mode.label} onclick={() => look({ table: mode.value })}><Icon size={16} aria-hidden="true" /></button>
          {/each}
        </div>
      </div>
      {#if table && list.length}
        <div class="lib-cols label-caps h-8 border-b border-line" aria-hidden="true">
          <span></span>
          <span class="max-2xl:hidden">{T.columns.id}</span>
          <span>{T.columns.title}</span>
          <span class="max-lg:hidden">{T.columns.authors}</span>
          <span>{T.columns.year}</span>
          <span class="max-md:hidden">{T.columns.field}</span>
          <span class="max-xl:hidden">{T.columns.added}</span>
          <span></span>
        </div>
      {/if}
    </div>

    {#if list.length}
      <VirtualList items={list} {height} label={T.list}>
        {#snippet row(job: Job)}<LibraryRow {job} {table} place={read[stableKey(job.paper.key)]} chosen={chosen.has(job.id)} onchoose={(on, range) => choose(job, on, range)} />{/snippet}
      </VirtualList>
    {:else}
      <EmptyState title={T.noMatchTitle} text={T.noMatch}><button type="button" class="btn" onclick={reset}>{T.reset}</button></EmptyState>
    {/if}
    {#if picked.length}
      <BatchBar count={picked.length} onclear={() => (chosen = new Set())}>
        <button type="button" class="btn" onclick={remove}><Trash2 size={15} aria-hidden="true" />{T.removeShort}</button>
        <button type="button" class="btn btn-primary" aria-disabled={exporting} onclick={() => save(picked)}><Quote size={15} aria-hidden="true" />{T.export}</button>
      </BatchBar>
    {/if}
  {/if}
</div>

<style>
  /* A small switch at the end of the line of counts: 2 rem, as high as the button beside it. */
  .view > button {
    min-height: 1.5rem;
    width: 2rem;
    padding: 0;
  }
</style>
