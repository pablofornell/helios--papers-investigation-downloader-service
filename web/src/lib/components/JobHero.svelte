<script lang="ts">
  import Pause from '@lucide/svelte/icons/pause';
  import Timer from '@lucide/svelte/icons/timer';
  import type { Job } from '../api/types';
  import { bytes, percent, speed } from '../format';
  import { countdown } from '../state/countdown.svelte';
  import { live } from '../state/live.svelte';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';
  import { tex } from '../tex';
  import JobActions from './JobActions.svelte';
  import Notice from './Notice.svelte';
  import PrismScene from './PrismScene.svelte';
  import SignatureProgress from './SignatureProgress.svelte';

  // The running paper. Between two papers it shows the next one and says why it waits.
  let { job }: { job: Job } = $props();
  const D = S.downloads;
  const title = $derived(tex(job.paper.title));
  const runs = $derived(job.state === 'running');
  const pct = $derived(percent(job.done_bytes, job.total_bytes));
  const value = $derived(!runs ? 0 : pct == null ? null : job.done_bytes / job.total_bytes!);
  const wait = $derived(runs && job.wait_reason ? S.wait[job.wait_reason] : null);
  const next = countdown(() => (runs ? null : live.queue.next_start_at));
  const state = $derived(!runs ? (live.queue.paused ? 'paused' : next.seconds > 0 ? 'courtesy' : 'soon') : 'runs');
</script>

<article id="job-{job.id}" tabindex="-1" class="card grid overflow-hidden md:grid-cols-[minmax(0,21rem)_2rem_minmax(0,1fr)]" data-testid="job-hero" data-state={state} aria-label={title}>
  <PrismScene paper={job.paper} {value} active={runs && !wait} class="h-40 bg-sunk md:h-auto" />
  <SignatureProgress paper={job.paper} {value} direction="bottom" class="hidden md:block" />
  <SignatureProgress paper={job.paper} {value} direction="right" label={D.progressOf(title)} class="h-5 md:h-0" />
  <div class="flex min-w-0 flex-col p-5 md:col-start-3 md:row-start-1 md:p-7">
    <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
      {#if runs}
        <p class="nums title text-5xl leading-none tracking-tight" data-testid="percent">{#if pct == null}{bytes(job.done_bytes)}{:else}{pct}<span class="text-2xl text-ink-3">%</span>{/if}</p>
        <p class="nums text-ink-2">{wait ? wait.title : D.amount(bytes(job.done_bytes), job.total_bytes == null ? null : bytes(job.total_bytes), speed(job.speed_bps))}</p>
      {:else if state === 'paused'}
        <p class="title flex items-center gap-2 text-3xl leading-none"><Pause size={24} aria-hidden="true" />{D.pausedTitle}</p>
      {:else if state === 'courtesy'}
        <p class="nums title text-5xl leading-none tracking-tight" data-testid="countdown">{next.seconds}<span class="text-2xl text-ink-3"> {D.seconds}</span></p>
        <p class="text-ink-2">{D.untilNext}</p>
      {:else}
        <p class="title text-3xl leading-none">{D.startsSoon}</p>
      {/if}
    </div>

    <h3 class="title mt-5 line-clamp-3 text-[1.375rem] leading-[1.3]"><a class="hover:underline" href={href.job(job.id)}>{title}</a></h3>
    <p class="mt-1 truncate text-ink-2">{job.paper.authors.slice(0, 5).map(tex).join(', ')}{job.paper.authors.length > 5 ? ` ${S.paper.moreAuthors(job.paper.authors.length - 5)}` : ''}</p>
    {#if state === 'courtesy'}
      <p class="mt-4 flex gap-2 text-sm text-ink-2" data-testid="courtesy"><Timer size={16} class="mt-0.5 shrink-0 text-sun-ink" aria-hidden="true" />{D.courtesy}</p>
    {:else if state === 'paused'}
      <p class="mt-4 text-sm text-ink-2">{D.pausedText}</p>
    {/if}
    {#if wait}<div class="mt-4"><Notice tone="warn" title={wait.title}><p>{wait.text}</p></Notice></div>{/if}
    <div class="mt-auto pt-5"><JobActions {job} /></div>
  </div>
</article>
