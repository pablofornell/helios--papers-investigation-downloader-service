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
  import DrawerScene from './DrawerScene.svelte';
  import JobActions from './JobActions.svelte';
  import Notice from './Notice.svelte';
  import SignatureProgress from './SignatureProgress.svelte';

  // The running paper: its card goes down into the drawer. Between two papers it shows the next one, still, and
  // says why it waits.
  let { job }: { job: Job } = $props();
  const D = S.downloads;
  const title = $derived(tex(job.paper.title));
  const runs = $derived(job.state === 'running');
  const pct = $derived(percent(job.done_bytes, job.total_bytes));
  const value = $derived(!runs ? 0 : pct == null ? null : job.done_bytes / job.total_bytes!);
  const wait = $derived(runs && job.wait_reason ? S.wait[job.wait_reason] : null);
  const next = countdown(() => (runs ? null : live.queue.next_start_at));
  const state = $derived(!runs ? (live.queue.paused ? 'paused' : next.seconds > 0 ? 'courtesy' : 'soon') : 'runs');
  const authors = $derived(job.paper.authors.slice(0, 5).map(tex).join(', ') + (job.paper.authors.length > 5 ? ` ${S.paper.moreAuthors(job.paper.authors.length - 5)}` : ''));
</script>

<article id="job-{job.id}" tabindex="-1" class="card grid overflow-hidden md:grid-cols-[16rem_minmax(0,1fr)] lg:grid-cols-[18rem_minmax(0,1fr)]" data-testid="job-hero" data-state={state} aria-label={title}>
  <DrawerScene paper={job.paper} {value} active={runs && !wait} class="h-36 border-b border-line bg-sunk px-4 pt-3 md:h-auto md:border-r md:border-b-0 md:px-5" />
  <div class="flex min-w-0 flex-col p-5 md:p-6">
    <div class="flex min-h-12 flex-wrap items-baseline gap-x-3 gap-y-1">
      {#if runs}
        <p class="nums title text-5xl leading-none tracking-tight" data-testid="percent">{#if pct == null}{bytes(job.done_bytes)}{:else}{pct}<span class="text-2xl text-ink-3">%</span>{/if}</p>
        <p class="nums text-ink-2">{wait ? wait.title : D.amount(bytes(job.done_bytes), job.total_bytes == null ? null : bytes(job.total_bytes), speed(job.speed_bps))}</p>
      {:else if state === 'paused'}
        <p class="title flex items-center gap-2 self-center text-3xl leading-none"><Pause size={24} aria-hidden="true" />{D.pausedTitle}</p>
      {:else if state === 'courtesy'}
        <p class="nums title text-5xl leading-none tracking-tight" data-testid="countdown">{next.seconds}<span class="text-2xl text-ink-3"> {D.seconds}</span></p>
        <p class="text-ink-2">{D.untilNext}</p>
      {:else}
        <p class="title self-center text-3xl leading-none">{D.startsSoon}</p>
      {/if}
    </div>

    <SignatureProgress paper={job.paper} {value} label={D.progressOf(title)} class="mt-4 h-3.5" />

    <h3 class="title mt-5 line-clamp-3 text-[1.375rem] leading-[1.3] text-balance"><a class="hover:underline hover:decoration-line-strong hover:underline-offset-4" href={href.job(job.id)}>{title}</a></h3>
    <p class="mt-1.5 truncate text-ink-2">{authors}</p>
    {#if job.paper.arxiv_id || job.paper.primary_category}
      <p class="callno mt-1 text-ink-3">{[job.paper.arxiv_id, job.paper.primary_category].filter(Boolean).join(' · ')}</p>
    {/if}
    {#if state === 'courtesy'}
      <p class="mt-4 flex gap-2 text-sm text-ink-2" data-testid="courtesy"><Timer size={16} class="mt-0.5 shrink-0 text-ink-3" aria-hidden="true" />{D.courtesy}</p>
    {:else if state === 'paused'}
      <p class="mt-4 text-sm text-ink-2">{D.pausedText}</p>
    {/if}
    {#if wait}<div class="mt-4"><Notice tone="warn" title={wait.title}><p>{wait.text}</p></Notice></div>{/if}
    <div class="mt-auto pt-5"><JobActions {job} /></div>
  </div>
</article>
