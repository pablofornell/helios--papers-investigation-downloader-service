<script lang="ts">
  import BookOpen from '@lucide/svelte/icons/book-open';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import { cancelAll, clearJobs, retryAll } from '../lib/actions';
  import type { Job } from '../lib/api/types';
  import EmptyState from '../lib/components/EmptyState.svelte';
  import ErrorState from '../lib/components/ErrorState.svelte';
  import FirstRun from '../lib/components/FirstRun.svelte';
  import JobHero from '../lib/components/JobHero.svelte';
  import JobRow from '../lib/components/JobRow.svelte';
  import { fullDate, relative } from '../lib/format';
  import { live } from '../lib/state/live.svelte';
  import { href, router } from '../lib/state/router.svelte';
  import { S } from '../lib/strings';
  import { tex } from '../lib/tex';

  const D = S.downloads;
  const STEP = 50;
  /** How many finished papers stand at the end of the page. The library has all of them. */
  const LAST = 3;
  /** How many rows each list shows now. */
  const limits = $state({ failed: STEP, queued: STEP, cancelled: STEP });
  type Section = keyof typeof limits;

  // A link to one job: bring it into view. Once, so that later events do not move the page.
  let shownJob = '';
  $effect(() => {
    const id = router.route.params.get('job') ?? '';
    if (id === shownJob || !live.loaded) return;
    shownJob = id;
    if (!id) return;
    for (const name of ['failed', 'queued', 'cancelled'] as const) {
      const place = live[name].findIndex((job) => job.id === id);
      if (place >= limits[name]) limits[name] = place + STEP;
    }
    // After the router scrolled the new page to its top.
    setTimeout(() => mark(id));
  });
  function mark(id: string) {
    const card = document.getElementById(`job-${id}`);
    if (!card) return;
    card.focus();
    card.classList.add('marked');
    card.addEventListener('blur', () => card.classList.remove('marked'), { once: true });
  }

  const hero = $derived(live.running ?? live.queued[0] ?? null);
  /** The next one stands in the hero while nothing runs. */
  const line = $derived(live.running ? live.queued : live.queued.slice(1));
  const nothing = $derived(!hero && !live.failed.length && !live.cancelled.length);
  const paused = $derived(live.queue.paused);
  const working = $derived(live.busy.has('queue'));
  const finished = $derived(live.done.slice(0, LAST));
</script>

{#snippet heading(id: string, text: string, n: number, danger = false)}
  <h2 {id} class="section-title flex items-center gap-2">
    {#if danger}<CircleAlert size={18} class="shrink-0 text-danger" aria-hidden="true" />{/if}{text}<span class={['badge', danger && 'failed']}>{n.toLocaleString('en')}</span>
  </h2>
{/snippet}
{#snippet list(jobs: Job[], name: Section)}
  <ul class="hairlines mt-3">{#each jobs.slice(0, limits[name]) as job, i (job.id)}<li><JobRow {job} position={name === 'queued' ? i + (live.running ? 1 : 2) : null} /></li>{/each}</ul>
  {#if jobs.length > limits[name]}<button type="button" class="btn mt-4" onclick={() => (limits[name] += 200)}>{D.showMore(jobs.length - limits[name])}</button>{/if}
{/snippet}

<div class="frame pt-7 pb-16 md:pt-9">
  <div class="flex min-h-10 flex-wrap items-center justify-between gap-x-6 gap-y-3">
    <h1 tabindex="-1" class="page-title">{D.title}</h1>
    {#if live.loaded && (hero || paused)}
      <button type="button" class={['btn', paused && 'btn-primary']} aria-disabled={working} onclick={() => !working && live.setPaused(!paused)}>{#if paused}<Play size={15} aria-hidden="true" />{D.resumeQueue}{:else}<Pause size={15} aria-hidden="true" />{D.pauseQueue}{/if}</button>
    {/if}
  </div>
  <div class="mt-5 empty:hidden"><FirstRun /></div>

  {#if !live.loaded && live.error}
    <ErrorState error={live.error} onretry={() => live.refresh()} />
  {:else if !live.loaded}
    <div class="mt-6" role="status" aria-label={S.common.loading} data-testid="skeletons">
      <div class="skeleton h-72 rounded-card md:h-64"></div>
      <div class="skeleton mt-10 h-6 w-40"></div>
      <div class="mt-3 space-y-3"><div class="skeleton h-16"></div><div class="skeleton h-16"></div></div>
    </div>
  {:else if nothing}
    <EmptyState title={paused ? D.emptyPausedTitle : D.emptyTitle} text={paused ? D.emptyPausedText : D.emptyText}>
      <a class="btn btn-primary" href={href.discover()}>{D.toDiscover}</a>
      {#if live.done.length}<a class="btn" href={href.library()}>{D.toLibrary}</a>{/if}
    </EmptyState>
  {:else}
    {#if hero}
      <section class="mt-6" aria-labelledby="sec-now">
        <h2 id="sec-now" class="sr-only">{live.running ? D.now : D.nextUp}</h2>
        {#key hero.id}<JobHero job={hero} />{/key}
        {#if paused && live.running}<p class="mt-3 flex items-center gap-2 text-sm text-ink-2" role="status"><Pause size={15} class="shrink-0 text-ink-3" aria-hidden="true" />{D.pausedAfter}</p>{/if}
      </section>
    {/if}

    {#if live.failed.length}
      <section class="mt-10" aria-labelledby="sec-failed">
        <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
          {@render heading('sec-failed', D.failed, live.failed.length, true)}
          {#if live.failed.length > 1}<div class="flex gap-1.5"><button type="button" class="btn btn-sm" onclick={() => retryAll(live.failed)}>{D.retryAll}</button><button type="button" class="btn btn-sm btn-ghost" onclick={() => clearJobs(live.failed)}>{D.clearAll}</button></div>{/if}
        </div>
        <p class="mt-1 max-w-2xl text-sm text-ink-2">{D.failedText}</p>
        {@render list(live.failed, 'failed')}
      </section>
    {/if}

    {#if line.length}
      <section class="mt-10" aria-labelledby="sec-queued">
        <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
          {@render heading('sec-queued', D.waiting, line.length)}
          {#if line.length > 1}<button type="button" class="btn btn-sm btn-ghost" onclick={() => cancelAll(live.queued)}>{D.cancelAll}</button>{/if}
        </div>
        <p class="mt-1 max-w-2xl text-sm text-ink-2">{D.waitingText}</p>
        {@render list(line, 'queued')}
      </section>
    {/if}

    {#if live.cancelled.length}
      <section class="mt-10" aria-labelledby="sec-cancelled">
        <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
          {@render heading('sec-cancelled', D.cancelledTitle, live.cancelled.length)}
          <button type="button" class="btn btn-sm btn-ghost" onclick={() => clearJobs(live.cancelled)}>{D.clearAll}</button>
        </div>
        {@render list(live.cancelled, 'cancelled')}
      </section>
    {/if}

    {#if finished.length}
      <section class="mt-10" aria-labelledby="sec-done" data-testid="finished">
        <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
          <h2 id="sec-done" class="section-title flex items-center gap-2"><CircleCheck size={18} class="shrink-0 text-ok" aria-hidden="true" />{D.finishedTitle}</h2>
          <a class="link text-sm" href={href.library()}>{D.allInLibrary(live.done.length)}</a>
        </div>
        <ul class="hairlines mt-3">
          {#each finished as job (job.id)}
            {@const title = tex(job.paper.title)}
            <li class="flex min-h-13 items-center gap-x-4 py-1.5">
              <span class="callno w-24 shrink-0 truncate text-xs text-ink-3 max-sm:hidden">{job.paper.arxiv_id ?? ''}</span>
              <a class="title min-w-0 flex-1 truncate text-[0.9375rem] hover:underline hover:decoration-line-strong hover:underline-offset-4" href={href.job(job.id)}>{title}</a>
              <span class="nums shrink-0 text-sm text-ink-3 max-md:hidden" title={fullDate(job.finished_at)}>{relative(job.finished_at)}</span>
              <a class="btn btn-sm btn-ghost shrink-0" href={href.read(job.id)} aria-label={S.paper.readOf(title)}><BookOpen size={15} aria-hidden="true" />{S.paper.read}</a>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {/if}
</div>

<style>
  .failed {
    background: var(--danger-soft);
    color: var(--danger);
  }
</style>
