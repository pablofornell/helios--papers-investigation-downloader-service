<script lang="ts">
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';
  import CaseSensitive from '@lucide/svelte/icons/case-sensitive';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import Contrast from '@lucide/svelte/icons/contrast';
  import CornerUpLeft from '@lucide/svelte/icons/corner-up-left';
  import Info from '@lucide/svelte/icons/info';
  import ListTree from '@lucide/svelte/icons/list-tree';
  import Minus from '@lucide/svelte/icons/minus';
  import Moon from '@lucide/svelte/icons/moon';
  import Plus from '@lucide/svelte/icons/plus';
  import Search from '@lucide/svelte/icons/search';
  import Sun from '@lucide/svelte/icons/sun';
  import X from '@lucide/svelte/icons/x';
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import '../lib/reader/viewer.css';
  import { api } from '../lib/api/client';
  import EmptyState from '../lib/components/EmptyState.svelte';
  import SignatureProgress from '../lib/components/SignatureProgress.svelte';
  import Spinner from '../lib/components/Spinner.svelte';
  import { Engine, type Failure, type OutlineItem, type Spot } from '../lib/reader/engine';
  import { fileName } from '../lib/paperref';
  import { placeOf, savePlace } from '../lib/reading';
  import { live } from '../lib/state/live.svelte';
  import { href } from '../lib/state/router.svelte';
  import { session } from '../lib/state/session.svelte';
  import { toasts } from '../lib/state/toasts.svelte';
  import { S } from '../lib/strings';
  import { tex } from '../lib/tex';

  let { jobId }: { jobId: string } = $props();
  const R = S.reader;
  const LIGHTS = ['bright', 'dim', 'dark'] as const;
  type Light = (typeof LIGHTS)[number];
  const KEY = 'pids.reader.light';

  function remembered(): Light {
    try {
      const value = localStorage.getItem(KEY) as Light;
      return LIGHTS.includes(value) ? value : 'bright';
    } catch {
      return 'bright';
    }
  }

  const job = $derived(live.byId(jobId));
  const title = $derived(job ? tex(job.paper.title) : R.title);

  let container = $state<HTMLDivElement>();
  let engine = $state.raw<Engine | null>(null);
  let pages = $state(0);
  let page = $state(1);
  let typed = $state('1');
  let scale = $state(1);
  let loaded = $state<number | null>(0);
  let failure = $state<Failure | null>(null);
  let light = $state<Light>(remembered());
  let outline = $state.raw<OutlineItem[] | null>(null);
  let outlineOpen = $state(false);
  let finding = $state(false);
  let query = $state('');
  let matchCase = $state(false);
  let found = $state<{ at: number; total: number; state: 'found' | 'none' | 'searching' } | null>(null);
  let back = $state.raw<Spot | null>(null);
  let findInput = $state<HTMLInputElement>();
  let pageInput = $state<HTMLInputElement>();
  let outlineButton = $state<HTMLButtonElement>();

  // Open once, as soon as the list of jobs is there. Later events about the job must not open it again.
  const ready = $derived(job?.state === 'done');
  $effect(() => {
    if (!ready || !container) return;
    const key = untrack(() => live.byId(jobId)!.paper.key);
    const start = placeOf(key)?.page ?? 1;
    const reader = new Engine(container, {
      onprogress: (part) => (loaded = part),
      onready: (count) => {
        pages = count;
        if (start > 1 && start <= count) toasts.announce(R.resumed(start));
        void reader.outline().then((items) => (outline = items));
        container?.focus({ preventScroll: true });
      },
      onpage: (now) => {
        page = now;
        if (document.activeElement !== pageInput) typed = String(now);
        if (pages) savePlace(key, now, pages);
      },
      onscale: (now) => (scale = now),
      onfind: (result) => (found = result),
      onjump: (from) => (back = from),
    });
    engine = reader;
    reader.open(api.pdfUrl(jobId), start).catch((error: unknown) => {
      failure = (error as { failure?: Failure }).failure ?? 'damaged';
      // This question finds out if the session is over, and then the login shows.
      if (failure === 'signed_out') void session.loadSettings();
    });
    return () => {
      engine = null;
      reader.destroy();
    };
  });

  const nextLight = $derived(LIGHTS[(LIGHTS.indexOf(light) + 1) % LIGHTS.length]!);
  function cycleLight() {
    light = nextLight;
    toasts.announce(R.light[light]);
    try {
      localStorage.setItem(KEY, light);
    } catch {
      // It works until the page closes.
    }
  }

  function goTyped(event: SubmitEvent) {
    event.preventDefault();
    const wanted = Math.min(pages, Math.max(1, Math.round(Number(typed)) || page));
    back = null;
    if (engine) engine.page = wanted;
    typed = String(wanted);
    container?.focus({ preventScroll: true });
    toasts.announce(R.moved(wanted, pages));
  }
  function step(by: 1 | -1) {
    if (engine) engine.page = page + by;
  }

  async function openFind() {
    finding = true;
    await tick();
    findInput?.focus();
    findInput?.select();
    if (query) engine?.find(query, matchCase);
  }
  function closeFind() {
    finding = false;
    found = null;
    engine?.endFind();
    container?.focus({ preventScroll: true });
  }
  function typedFind() {
    found = null;
    if (query.trim()) engine?.find(query, matchCase);
    else engine?.endFind();
  }
  function toggleOutline() {
    outlineOpen = !outlineOpen;
  }
  function goBack() {
    if (back) engine?.back(back);
    back = null;
    container?.focus({ preventScroll: true });
  }
  function follow(item: OutlineItem) {
    engine?.go(item.dest);
    if (window.innerWidth < 1024) outlineOpen = false;
    container?.focus({ preventScroll: true });
  }

  function onkeydown(event: KeyboardEvent) {
    if (!pages || document.querySelector('dialog[open]')) return;
    const command = event.ctrlKey || event.metaKey;
    const key = event.key.toLowerCase();
    if (command && !event.altKey) {
      if (key === 'f' || key === 'g') {
        event.preventDefault();
        if (key === 'f' || !finding) void openFind();
        else engine?.find(query, matchCase, event.shiftKey ? 'previous' : 'next');
      } else if (key === '=' || key === '+') {
        event.preventDefault();
        engine?.zoom(1);
      } else if (key === '-') {
        event.preventDefault();
        engine?.zoom(-1);
      } else if (key === '0') {
        event.preventDefault();
        engine?.fit('auto');
      }
      return;
    }
    if (event.altKey) return;
    if (key === 'escape') {
      if (finding) closeFind();
      else if (outlineOpen) {
        outlineOpen = false;
        outlineButton?.focus();
      }
      return;
    }
    if ((event.target as Element).closest('input, textarea, select')) return;
    // On a page that is wider than the screen, left and right move the page itself.
    const wide = container ? container.scrollWidth > container.clientWidth + 1 : false;
    if ((key === 'arrowright' && !wide) || key === 'n') step(1);
    else if ((key === 'arrowleft' && !wide) || key === 'p') step(-1);
    else if (key === 'home') engine && (engine.page = 1);
    else if (key === 'end') engine && (engine.page = pages);
    else if (key === '+' || key === '=') engine?.zoom(1);
    else if (key === '-') engine?.zoom(-1);
    else if (key === '0') engine?.fit('auto');
    else if (key === 'o') toggleOutline();
    else if (key === '/') void openFind();
    else if (key === 'g') pageInput?.select();
    else if (key === 'd') cycleLight();
    else return;
    event.preventDefault();
  }

  // The page behind must not scroll on a phone, and a bar at the bottom is not there.
  onMount(() => {
    toasts.lift = 0;
  });
  onDestroy(() => toasts.announce(''));

  const problem = $derived(
    live.loaded && !job ? { title: S.paper.notFoundTitle, text: S.paper.noJobText }
    : live.loaded && job && job.state !== 'done' ? { title: R.notDoneTitle, text: R.notDoneText }
    : failure === 'gone' ? { title: R.goneTitle, text: R.goneText }
    : failure === 'storage' ? S.errors.byCode.storage_unavailable!
    : failure === 'offline' || failure === 'signed_out' ? S.errors.byCode.offline!
    : failure ? { title: R.failedTitle, text: R.failedText }
    : null,
  );
</script>

<svelte:window {onkeydown} />

<!-- Always dark around the page, in both themes. -->
<div class="reader" data-theme="dark" data-light={light} data-testid="reader">
  <header class="bar">
    <a class="btn btn-ghost btn-icon" href={job ? href.job(jobId) : href.library()} aria-label={R.back} title={R.back}><ArrowLeft size={19} aria-hidden="true" /></a>
    {#if outline?.length}
      <button bind:this={outlineButton} type="button" class="btn btn-ghost btn-icon" aria-expanded={outlineOpen} aria-controls="reader-outline" aria-label={R.outline} title={R.outline} onclick={toggleOutline}><ListTree size={18} aria-hidden="true" /></button>
    {/if}
    <div class="min-w-0 flex-1 max-sm:sr-only">
      <h1 tabindex="-1" class="title truncate text-[0.9375rem] leading-5" title={title}>{title}</h1>
      {#if job?.paper.arxiv_id}<p class="callno truncate text-2xs leading-4 text-ink-3 max-lg:hidden">{job.paper.arxiv_id}</p>{/if}
    </div>
    {#if pages}
      <form class="cluster max-sm:mr-auto" onsubmit={goTyped}>
        <button type="button" class="btn btn-ghost btn-icon btn-sm max-sm:hidden" aria-label={R.previous} title={R.previous} disabled={page <= 1} onclick={() => step(-1)}><ChevronUp size={18} aria-hidden="true" /></button>
        <input bind:this={pageInput} class="page-field nums" inputmode="numeric" maxlength="5" aria-label={R.page} bind:value={typed} onfocus={(event) => event.currentTarget.select()} onblur={() => (typed = String(page))} autocomplete="off" />
        <span class="nums pr-1 text-sm whitespace-nowrap text-ink-2 max-sm:pr-2" data-testid="page-count">{R.pageOf(pages)}</span>
        <button type="button" class="btn btn-ghost btn-icon btn-sm max-sm:hidden" aria-label={R.next} title={R.next} disabled={page >= pages} onclick={() => step(1)}><ChevronDown size={18} aria-hidden="true" /></button>
      </form>
      <div class="flex flex-1 items-center justify-end gap-0.5 max-sm:flex-none">
        <div class="cluster zoom mr-1">
          <button type="button" class="btn btn-ghost btn-icon btn-sm" aria-label={R.zoomOut} title={R.zoomOut} onclick={() => engine?.zoom(-1)}><Minus size={17} aria-hidden="true" /></button>
          <button type="button" class="btn btn-ghost btn-sm nums min-w-13 px-1!" aria-label={R.zoomLabel(Math.round(scale * 100))} title={R.fitWidth} onclick={() => engine?.fit('page-width')} data-testid="zoom">{R.zoom(Math.round(scale * 100))}</button>
          <button type="button" class="btn btn-ghost btn-icon btn-sm" aria-label={R.zoomIn} title={R.zoomIn} onclick={() => engine?.zoom(1)}><Plus size={17} aria-hidden="true" /></button>
        </div>
        <button type="button" class="btn btn-ghost btn-icon" aria-label={R.lightNext(R.light[light], R.light[nextLight])} title={R.light[light]} onclick={cycleLight}>
          {#if light === 'bright'}<Sun size={18} aria-hidden="true" />{:else if light === 'dim'}<Contrast size={18} aria-hidden="true" />{:else}<Moon size={18} aria-hidden="true" />{/if}
        </button>
        <button type="button" class="btn btn-ghost btn-icon" aria-expanded={finding} aria-label={R.find} title={R.find} onclick={() => (finding ? closeFind() : void openFind())}><Search size={18} aria-hidden="true" /></button>
        <a class="btn btn-ghost btn-icon" href={href.job(jobId)} aria-label={R.details} title={R.details}><Info size={18} aria-hidden="true" /></a>
      </div>
    {:else}<span class="sm:hidden"></span>{/if}
  </header>
  {#if job}<SignatureProgress paper={job.paper} value={pages ? page / pages : 0} class="h-1 shrink-0" />{/if}

  <div class="relative flex min-h-0 flex-1">
    {#if outlineOpen && outline}
      <nav id="reader-outline" class="outline-panel" aria-label={R.outline}>
        <div class="flex h-12 shrink-0 items-center justify-between border-b border-line pr-2 pl-4"><h2 class="label-caps">{R.outline}</h2><button type="button" class="btn btn-ghost btn-icon btn-sm" aria-label={R.closeOutline} onclick={() => { outlineOpen = false; outlineButton?.focus(); }}><X size={16} aria-hidden="true" /></button></div>
        <ul class="min-h-0 flex-1 overflow-y-auto px-2 py-2">
          {#each outline as item (item.id)}<li><button type="button" class={['entry w-full rounded-tag py-1.5 pr-2 text-left text-sm leading-5', item.level ? 'text-ink-2' : 'font-medium text-ink']} style:padding-left="{0.625 + item.level * 0.9}rem" onclick={() => follow(item)}>{item.title}</button></li>{/each}
        </ul>
      </nav>
    {/if}

    <div class="relative min-w-0 flex-1">
      <!-- PDF.js needs this frame: an absolute box with one box inside. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div bind:this={container} class="pages absolute inset-0 overflow-auto" tabindex="0" role="region" aria-label={R.label(title)} hidden={Boolean(problem)} data-testid="pages"><div class="pdfViewer"></div></div>

      {#if finding}
        <div class="find" role="search" aria-label={R.find}>
          <input bind:this={findInput} bind:value={query} oninput={typedFind} class="min-w-0 flex-1 bg-transparent px-2 text-base outline-none" placeholder={R.findPlaceholder} aria-label={R.findPlaceholder} autocomplete="off" spellcheck="false" onkeydown={(event) => {
            if (event.key !== 'Enter') return;
            event.preventDefault();
            if (query.trim()) engine?.find(query, matchCase, event.shiftKey ? 'previous' : 'next');
          }} />
          <span class="nums shrink-0 text-sm text-ink-2" role="status" data-testid="matches">{#if query.trim() && found}{found.state === 'searching' ? R.searching : R.matches(found.at, found.total)}{/if}</span>
          <button type="button" class="btn btn-ghost btn-icon btn-sm" aria-pressed={matchCase} aria-label={R.matchCase} title={R.matchCase} onclick={() => { matchCase = !matchCase; typedFind(); }}><CaseSensitive size={18} aria-hidden="true" /></button>
          <button type="button" class="btn btn-ghost btn-icon btn-sm" aria-label={R.findPrevious} title={R.findPrevious} disabled={!found?.total} onclick={() => engine?.find(query, matchCase, 'previous')}><ChevronUp size={17} aria-hidden="true" /></button>
          <button type="button" class="btn btn-ghost btn-icon btn-sm" aria-label={R.findNext} title={R.findNext} disabled={!found?.total} onclick={() => engine?.find(query, matchCase, 'next')}><ChevronDown size={17} aria-hidden="true" /></button>
          <button type="button" class="btn btn-ghost btn-icon btn-sm" aria-label={R.findClose} title={R.findClose} onclick={closeFind}><X size={16} aria-hidden="true" /></button>
        </div>
      {/if}

      {#if back && pages}
        <div class="absolute inset-x-0 bottom-5 flex justify-center">
          <div class="flex rounded-full border border-line-strong bg-surface shadow-pop">
            <button type="button" class="btn btn-ghost rounded-full!" onclick={goBack}><CornerUpLeft size={15} aria-hidden="true" />{R.backTo(back.page)}</button>
            <button type="button" class="btn btn-ghost btn-icon rounded-full!" aria-label={S.common.dismiss} onclick={() => (back = null)}><X size={14} aria-hidden="true" /></button>
          </div>
        </div>
      {/if}

      {#if problem}
        <div class="absolute inset-0 flex items-center justify-center overflow-auto" role="alert">
          <EmptyState tone="error" title={problem.title} text={problem.text}>
            {#if failure === 'offline' || failure === 'storage'}<button type="button" class="btn btn-primary" onclick={() => location.reload()}>{S.common.retry}</button>{/if}
            {#if failure === 'damaged'}<a class="btn" href={api.pdfUrl(jobId)} download={fileName(job?.path ?? null)}>{S.paper.savePdf}</a>{/if}
            <a class="btn" href={job ? href.job(jobId) : href.library()}>{job ? R.toPaper : S.paper.toLibrary}</a>
          </EmptyState>
        </div>
      {:else if !pages}
        <div class="absolute inset-0 flex flex-col items-center justify-center gap-4 px-6 text-center" data-testid="reader-loading">
          {#if job}<SignatureProgress paper={job.paper} value={loaded} class="h-3 w-56" />{:else}<Spinner size={22} />{/if}
          <p class="nums text-ink-2" role="status">{R.loading}</p>
          {#if job}<p class="title line-clamp-2 max-w-md text-lg text-balance text-ink">{title}</p>{/if}
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .reader {
    position: fixed;
    inset: 0;
    z-index: 35;
    display: flex;
    flex-direction: column;
    background: var(--sunk);
    color: var(--ink);
  }
  .bar {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: 0.25rem;
    min-height: 3.25rem;
    padding: 0 0.5rem;
    background: var(--bg);
  }
  /* Controls that belong together sit in one frame: the pages, the zoom. */
  .cluster {
    display: flex;
    align-items: center;
    gap: 0.125rem;
    padding: 0.125rem;
    border: 1px solid var(--line);
    border-radius: calc(var(--radius-ctl) + 0.125rem);
    background: var(--surface);
  }
  /* A phone zooms with two fingers. */
  @media (width < 40rem) {
    .zoom {
      display: none;
    }
  }
  /* A panel or the find bar is open. */
  .bar .btn[aria-expanded='true'] {
    background: var(--raised);
    color: var(--ink);
  }
  .entry:hover {
    background: var(--raised);
  }
  .page-field {
    width: 3.25rem;
    height: 2rem;
    border: 1px solid var(--control);
    border-radius: var(--radius-ctl);
    background: var(--sunk);
    font-size: 1rem;
    text-align: center;
  }
  .pages {
    outline-offset: -3px;
    overscroll-behavior: contain;
  }
  /* After a click or a key inside, the whole area has the focus. A frame around it would say nothing. */
  .pages:focus-visible {
    outline: none;
  }
  .find {
    position: absolute;
    top: 0.75rem;
    right: 1.25rem;
    z-index: 5;
    display: flex;
    align-items: center;
    gap: 0.125rem;
    width: min(27rem, calc(100% - 2.5rem));
    padding: 0.25rem;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-card);
    background: var(--surface);
    box-shadow: var(--shadow-pop);
  }
  .find:has(input:focus-visible) {
    border-color: var(--focus);
  }
  .outline-panel {
    display: flex;
    flex-direction: column;
    width: 19rem;
    flex-shrink: 0;
    border-right: 1px solid var(--line);
    background: var(--bg);
  }
  @media (width < 64rem) {
    .outline-panel {
      position: absolute;
      inset: 0 auto 0 0;
      z-index: 10;
      max-width: calc(100% - 3rem);
      box-shadow: var(--shadow-pop);
    }
  }
  /* The light of the page. The text layer stays as it is, so the selection keeps its color. */
  .reader[data-light='dim'] {
    --page-paper: #ccccc9;
  }
  .reader[data-light='dim'] :global(.canvasWrapper) {
    filter: sepia(0.22) brightness(0.8);
  }
  .reader[data-light='dark'] {
    --page-paper: #171717;
  }
  .reader[data-light='dark'] :global(.canvasWrapper) {
    filter: invert(0.91) hue-rotate(180deg);
  }
  .reader[data-light='dark'] :global(.textLayer .highlight) {
    --highlight-bg-color: rgb(255 190 46 / 0.35);
    --highlight-selected-bg-color: rgb(255 190 46 / 0.65);
  }
  .reader :global(.textLayer .highlight) {
    --highlight-bg-color: rgb(246 174 19 / 0.35);
    --highlight-selected-bg-color: rgb(222 110 0 / 0.5);
  }
</style>
