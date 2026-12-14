<script lang="ts">
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import type { Job } from '../api/types';
  import { fullDate, relative } from '../format';
  import { href } from '../state/router.svelte';
  import { explain, S } from '../strings';
  import { tex } from '../tex';
  import JobActions from './JobActions.svelte';
  import Signature from './Signature.svelte';

  let { job, position = null }: { job: Job; position?: number | null } = $props();
  const title = $derived(tex(job.paper.title));
  const problem = $derived(job.state === 'failed' && job.error ? explain(job.error.code) : null);
  const line = $derived([job.paper.authors[0] && tex(job.paper.authors[0]) + (job.paper.authors.length > 1 ? ` ${S.paper.etAl}` : ''), job.paper.year, job.paper.primary_category].filter(Boolean));
</script>

<article id="job-{job.id}" tabindex="-1" class="flex gap-4 py-3" data-testid="job-{job.state}" aria-label={title}>
  {#if position}<span class="nums title w-7 shrink-0 pt-0.5 text-right text-lg leading-6 text-ink-3" aria-hidden="true">{position}</span>{/if}
  <Signature paper={job.paper} class="w-2.5 self-stretch" />
  <div class="flex min-w-0 flex-1 flex-wrap items-center gap-x-4 gap-y-2">
    <div class="min-w-0 flex-1 basis-64">
      <h3 class="title line-clamp-2 text-[1.0625rem] leading-6"><a class="hover:underline" href={href.job(job.id)}>{title}</a></h3>
      <p class="nums flex flex-wrap gap-x-3.5 text-sm text-ink-3">{#each line as part (part)}<span>{part}</span>{/each}{#if position}<span class="sr-only">{S.downloads.position(position)}</span>{/if}<span class="max-sm:hidden" title={fullDate(job.created_at)}>{job.state === 'cancelled' ? S.downloads.cancelledWhen(relative(job.finished_at ?? job.created_at)) : S.downloads.addedWhen(relative(job.created_at))}</span></p>
      {#if problem && job.error}
        <div class="mt-2 max-w-2xl" data-testid="problem">
          <p class="flex gap-1.5 font-semibold text-danger"><CircleAlert size={16} class="mt-0.5 shrink-0" aria-hidden="true" />{problem.title}</p>
          <p class="text-ink-2">{#if job.error.code === 'storage_unavailable'}{S.downloads.storageText}{' '}<a class="link" href={href.settings()}>{S.storage.open}</a>{:else}{problem.text}{/if}</p>
          <details class="mt-1 text-sm text-ink-3"><summary class="w-fit hover:text-ink">{S.downloads.details}</summary><p class="mt-1 font-mono text-xs [overflow-wrap:anywhere]">{job.error.message} ({S.downloads.attempts(job.attempts)})</p></details>
        </div>
      {/if}
    </div>
    <JobActions {job} />
  </div>
</article>
