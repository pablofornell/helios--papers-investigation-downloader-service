<script lang="ts">
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import { cancelAll, clearJobs, retryAll } from '../lib/actions';
  import type { Job } from '../lib/api/types';
  import EmptyState from '../lib/components/EmptyState.svelte';
  import ErrorState from '../lib/components/ErrorState.svelte';
  import FirstRun from '../lib/components/FirstRun.svelte';
  import JobHero from '../lib/components/JobHero.svelte';
  import JobRow from '../lib/components/JobRow.svelte';
  import { live } from '../lib/state/live.svelte';
  import { href, router } from '../lib/state/router.svelte';
  import { S } from '../lib/strings';

  const D = S.downloads;
  const STEP = 50;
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
</script>

{#snippet heading(id: string, text: string, n: number)}
  <h2 {id} class="section-title">{text} <span class="nums font-normal text-ink-3">{n}</span></h2>
{/snippet}
{#snippet list(jobs: Job[], name: Section)}
  <ul class="mt-2 divide-y divide-line border-y border-line">{#each jobs.slice(0, limits[name]) as job, i (job.id)}<li><JobRow {job} position={name === 'queued' ? i + (live.running ? 1 : 2) : null} /></li>{/each}</ul>
  {#if jobs.length > limits[name]}<button type="button" class="btn mt-3" onclick={() => (limits[name] += 200)}>{D.showMore(jobs.length - limits[name])}</button>{/if}
{/snippet}

<div class="frame pt-7 pb-16 md:pt-9">
  <div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
    <h1 tabindex="-1" class="page-title">{D.title}</h1>
    {#if live.loaded && (hero || paused)}
      <button type="button" class={['btn', paused && 'btn-primary']} aria-disabled={working} onclick={() => !working && live.setPaused(!paused)}>{#if paused}<Play size={15} aria-hidden="true" />{D.resumeQueue}{:else}<Pause size={15} aria-hidden="true" />{D.pauseQueue}{/if}</button>
    {/if}
  </div>
  <div class="mt-5 empty:hidden"><FirstRun /></div>

  {#if !live.loaded && live.error}
    <ErrorState error={live.error} onretry={() => live.refresh()} />
  {:else if !live.loaded}
    <div class="mt-6 space-y-4" role="status" aria-label={S.common.loading} data-testid="skeletons"><div class="skeleton h-64"></div><div class="skeleton h-16"></div><div class="skeleton h-16"></div></div>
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
        {#if paused && live.running}<p class="mt-2.5 text-sm text-ink-2" role="status">{D.pausedAfter}</p>{/if}
      </section>
    {/if}

    {#if live.failed.length}
      <section class="mt-9" aria-labelledby="sec-failed">
        <div class="flex flex-wrap items-center justify-between gap-2">
          {@render heading('sec-failed', D.failed, live.failed.length)}
          {#if live.failed.length > 1}<div class="flex gap-2"><button type="button" class="btn btn-sm" onclick={() => retryAll(live.failed)}>{D.retryAll}</button><button type="button" class="btn btn-sm btn-ghost" onclick={() => clearJobs(live.failed)}>{D.clearAll}</button></div>{/if}
        </div>
        {@render list(live.failed, 'failed')}
      </section>
    {/if}

    {#if line.length}
      <section class="mt-9" aria-labelledby="sec-queued">
        <div class="flex flex-wrap items-center justify-between gap-2">
          {@render heading('sec-queued', D.waiting, line.length)}
          {#if line.length > 1}<button type="button" class="btn btn-sm btn-ghost" onclick={() => cancelAll(live.queued)}>{D.cancelAll}</button>{/if}
        </div>
        <p class="max-w-2xl text-sm text-ink-2">{D.waitingText}</p>
        {@render list(line, 'queued')}
      </section>
    {/if}

    {#if live.cancelled.length}
      <section class="mt-9" aria-labelledby="sec-cancelled">
        <div class="flex flex-wrap items-center justify-between gap-2">
          {@render heading('sec-cancelled', D.cancelledTitle, live.cancelled.length)}
          <button type="button" class="btn btn-sm btn-ghost" onclick={() => clearJobs(live.cancelled)}>{D.clearAll}</button>
        </div>
        {@render list(live.cancelled, 'cancelled')}
      </section>
    {/if}
  {/if}
</div>
