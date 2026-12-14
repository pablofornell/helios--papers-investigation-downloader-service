<script lang="ts">
  import ArrowDownToLine from '@lucide/svelte/icons/arrow-down-to-line';
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import FileSearch from '@lucide/svelte/icons/file-search';
  import FileUp from '@lucide/svelte/icons/file-up';
  import { tick, untrack } from 'svelte';
  import FirstRun from '../lib/components/FirstRun.svelte';
  import ImportRow from '../lib/components/ImportRow.svelte';
  import Notice from '../lib/components/Notice.svelte';
  import Spinner from '../lib/components/Spinner.svelte';
  import { importer, jobOfRow } from '../lib/state/importer.svelte';
  import { href, router } from '../lib/state/router.svelte';
  import { explain, S } from '../lib/strings';

  const T = S.import;
  const MAX = 1_048_576;
  let over = $state(false);
  let fileProblem = $state('');
  let files: HTMLInputElement;
  let heading = $state<HTMLElement>();

  // A link from the search field: `#/import?text=https://…/paper.pdf`.
  $effect(() => {
    const given = router.route.params.get('text');
    if (!given) return;
    untrack(() => {
      importer.text = given;
      router.replace(href.import());
      void read(given);
    });
  });

  async function read(text = importer.text) {
    fileProblem = '';
    if (new Blob([text]).size > MAX) {
      fileProblem = T.tooLarge;
      return;
    }
    if (await importer.read(text)) {
      await tick();
      heading?.focus();
    }
  }

  async function open(list: FileList | null | undefined) {
    const all = [...(list ?? [])];
    if (!all.length) return;
    if (all.reduce((sum, file) => sum + file.size, 0) > MAX) {
      fileProblem = T.tooLarge;
      return;
    }
    const text = (await Promise.all(all.map((file) => file.text()))).join('\n\n');
    importer.text = text;
    await read(text);
  }

  function ondrop(event: DragEvent) {
    event.preventDefault();
    over = false;
    if (event.dataTransfer?.files.length) void open(event.dataTransfer.files);
    else {
      const text = event.dataTransfer?.getData('text') ?? '';
      if (text) importer.text = importer.text.trim() ? `${importer.text.trim()}\n${text}` : text;
    }
  }

  /** The server has one code for all texts that it does not take. Its message says which limit it was. */
  const problem = $derived(
    !importer.error ? null
    : importer.error.code !== 'invalid_request' ? explain(importer.error.code)
    : /more than \d+ entries/.test(importer.error.message) ? { title: T.tooManyTitle, text: T.tooManyText }
    : { title: T.nothingTitle, text: T.nothingText },
  );

  const rows = $derived(importer.rows);
  const free = $derived(rows.filter((row) => row.state === 'ready' && !jobOfRow(row)));
  const chosen = $derived(importer.chosen);
  const unnamed = $derived(chosen.filter((row) => !row.entry.arxiv_id && !row.title.trim()).length);
  const here = $derived(rows.filter((row) => jobOfRow(row)).length);
  const all = $derived(free.length > 0 && free.every((row) => row.chosen));
</script>

<div class="frame max-w-5xl pt-7 pb-16 md:pt-9">
  <h1 tabindex="-1" class="page-title">{T.title}</h1>
  <p class="prose mt-1.5 max-w-2xl text-lg leading-7 text-ink-2">{T.intro}</p>
  <div class="mt-6 empty:hidden"><FirstRun /></div>

  <form class="mt-6" onsubmit={(event) => { event.preventDefault(); void read(); }}>
    <div
      class={['drop rounded-card border bg-surface', over ? 'border-ink' : 'border-control']}
      role="group"
      aria-label={T.boxLabel}
      ondragover={(event) => { event.preventDefault(); over = true; }}
      ondragleave={(event) => { if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node)) over = false; }}
      {ondrop}
    >
      <label class="sr-only" for="import-text">{T.textLabel}</label>
      <textarea id="import-text" bind:value={importer.text} rows={rows.length ? 4 : 9} class="block w-full resize-y bg-transparent px-4 py-3 font-mono text-sm leading-6 outline-none max-sm:text-base" placeholder={T.placeholder} autocomplete="off" autocapitalize="off" spellcheck="false" aria-describedby="import-problem" onkeydown={(event) => { if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) { event.preventDefault(); void read(); } }}></textarea>
      <div class="flex flex-wrap items-center gap-2 border-t border-line p-2">
        <button type="button" class="btn btn-ghost" onclick={() => files.click()}><FileUp size={16} aria-hidden="true" />{T.file}</button>
        <span class="text-sm text-ink-3 max-sm:hidden">{over ? T.dropNow : T.drop}</span>
        <input bind:this={files} type="file" multiple accept=".bib,.bibtex,.txt,text/plain,application/x-bibtex" class="sr-only" tabindex="-1" aria-label={T.file} onchange={async (event) => { const input = event.currentTarget; await open(input.files); input.value = ''; }} />
        {#if rows.length}<button type="button" class="btn btn-ghost ml-auto" onclick={() => importer.clear()}>{T.clear}</button>{/if}
        <button type="submit" class={['btn', !rows.length && 'btn-primary ml-auto']} disabled={!importer.text.trim() || importer.reading}>{#if importer.reading}<Spinner size={15} />{T.reading}{:else}{rows.length ? T.readAgain : T.read}{/if}</button>
      </div>
    </div>
    <div id="import-problem" role="alert">
      {#if fileProblem}<p class="mt-2 text-danger">{fileProblem}</p>
      {:else if problem}<p class="mt-2 text-danger"><span class="font-semibold">{problem.title}.</span> {problem.text}</p>{/if}
    </div>
  </form>

  {#if !rows.length}
    <section class="mt-9" aria-labelledby="import-how">
      <h2 id="import-how" class="section-title">{T.howTitle}</h2>
      <dl class="mt-3 grid gap-x-10 border-t border-line sm:grid-cols-3">
        {#each T.how as item (item.title)}<div class="border-line py-4 max-sm:border-b"><dt class="font-semibold">{item.title}</dt><dd class="text-ink-2">{item.text}</dd></div>{/each}
      </dl>
      <a class="link inline-flex items-center gap-1" href={href.discover({ source: 'scholar' })}>{T.toScholar}<ArrowRight size={14} aria-hidden="true" /></a>
    </section>
  {:else}
    <section class="mt-9" aria-labelledby="import-found">
      <h2 id="import-found" tabindex="-1" bind:this={heading} class="title text-2xl">{T.found(rows.length)}</h2>
      <p class="nums mt-0.5 text-ink-2" data-testid="import-summary">{T.summary(free.length, importer.missing.length, here)}{#if importer.ignored}{' '}{T.ignored(importer.ignored)}{/if}</p>

      {#if importer.looking || importer.missing.length || importer.looked}
        <div class="mt-4 rounded-card border border-line bg-surface px-4 py-3" data-testid="look">
          {#if importer.looking}
            {@const { done, total, found } = importer.looking}
            <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
              <div class="min-w-0 flex-1 basis-64">
                <p class="nums font-semibold" role="status">{T.looking(done, total)}</p>
                <p class="nums text-sm text-ink-2">{T.lookingText(found)}</p>
              </div>
              <button type="button" class="btn btn-sm" onclick={() => importer.stop()}>{T.stop}</button>
            </div>
            <div class="mt-3 h-1.5 overflow-hidden rounded-full bg-line" role="progressbar" aria-label={T.lookLabel} aria-valuemin={0} aria-valuemax={total} aria-valuenow={done}><div class="h-full rounded-full bg-act transition-[width] duration-500" style:width="{(done / total) * 100}%"></div></div>
          {:else}
            <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
              <div class="min-w-0 flex-1 basis-64">
                {#if importer.looked}<p class="nums font-semibold" role="status">{T.looked(importer.looked.found, importer.looked.total, importer.looked.stopped)}</p>{/if}
                {#if importer.missing.length}<p class={importer.looked ? 'text-ink-2' : ''}>{T.missing(importer.missing.length)}</p>{/if}
              </div>
              {#if importer.missing.length}<button type="button" class="btn" onclick={() => importer.look()}><FileSearch size={16} aria-hidden="true" />{T.look(importer.missing.length)}</button>{/if}
            </div>
          {/if}
        </div>
        {#if importer.lookError}<div class="mt-3"><Notice tone="warn" title={explain(importer.lookError.code).title} live><p>{T.lookStopped}</p></Notice></div>{/if}
      {/if}

      <div class="sticky top-14 z-10 mt-5 flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-line-strong bg-bg py-2.5 md:top-0">
        <label class="flex items-center gap-3.5 font-medium"><input type="checkbox" class="size-4.5" checked={all} disabled={!free.length} indeterminate={!all && chosen.length > 0} onchange={(event) => { const on = event.currentTarget.checked; for (const row of free) row.chosen = on; }} />{T.chooseAll(free.length)}</label>
        <p class="ml-auto text-sm text-sun-ink empty:hidden" role="status">{unnamed ? T.unnamed(unnamed) : ''}</p>
        <button type="button" class="btn btn-primary" disabled={!chosen.length || unnamed > 0 || importer.sending !== null} onclick={() => importer.download()}>
          {#if importer.sending}<Spinner size={15} /><span class="nums">{T.sending(importer.sending.done, importer.sending.total)}</span>{:else}<ArrowDownToLine size={16} aria-hidden="true" />{T.download(chosen.length)}{/if}
        </button>
      </div>
      <ul class="divide-y divide-line">{#each importer.rows as row, i (row.id)}<ImportRow bind:row={importer.rows[i]!} />{/each}</ul>
    </section>
  {/if}
</div>

<style>
  .drop:has(textarea:focus-visible) {
    outline: 2px solid var(--sun-strong);
    outline-offset: 2px;
  }
</style>
