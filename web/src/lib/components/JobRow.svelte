<script lang="ts">
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import type { Job } from '../api/types';
  import { fullDate, relative } from '../format';
  import { hostOf } from '../paperref';
  import { href } from '../state/router.svelte';
  import { explain, S } from '../strings';
  import { tex } from '../tex';
  import FieldTag from './FieldTag.svelte';
  import JobActions from './JobActions.svelte';
  import Signature from './Signature.svelte';

  // One paper in a list of Downloads, written like the head of its index card: the call number with the notches of
  // its edge, the title, then who, when and what. A failure has its cause and the next step under it.
  let { job, position = null }: { job: Job; position?: number | null } = $props();
  const D = S.downloads;
  const title = $derived(tex(job.paper.title));
  const problem = $derived(job.state === 'failed' && job.error ? explain(job.error.code) : null);
  const author = $derived(job.paper.authors[0] ? tex(job.paper.authors[0]) + (job.paper.authors.length > 1 ? ` ${S.paper.etAl}` : '') : '');
  const when = $derived(job.state === 'cancelled' ? D.cancelledWhen(relative(job.finished_at ?? job.created_at)) : D.addedWhen(relative(job.created_at)));
</script>

<article id="job-{job.id}" tabindex="-1" class={['row', position != null && 'placed', (job.state === 'queued' || job.state === 'running') && 'side']} data-testid="job-{job.state}" aria-label={title}>
  {#if position}<span class="place nums title text-ink-3" aria-hidden="true">{position}</span>{/if}
  <div class="body min-w-0">
    <p class="flex h-5 min-w-0 items-center gap-3 text-ink-3">
      {#if job.paper.arxiv_id}<span class="callno truncate text-xs">{job.paper.arxiv_id}</span>{:else}<span class="truncate text-xs">{hostOf(job.paper.pdf_url)}</span>{/if}
      <Signature paper={job.paper} direction="right" class="h-3 w-36" />
    </p>
    <h3 class={['title line-clamp-2 text-[1.0625rem] leading-6', job.state === 'cancelled' && 'text-ink-2']}><a class="hover:underline hover:decoration-line-strong hover:underline-offset-4" href={href.job(job.id)}>{title}</a></h3>
    <p class="mt-0.5 min-w-0 overflow-hidden text-sm text-ink-3"><span class="meta nums flex min-w-0 flex-wrap items-center">
      {#if author}<span class="truncate text-ink-2">{author}</span>{/if}
      {#if job.paper.year}<span>{job.paper.year}</span>{/if}
      {#if job.paper.primary_category}<span class="min-w-0"><FieldTag category={job.paper.primary_category} /></span>{/if}
      <span class="max-sm:hidden" title={fullDate(job.state === 'cancelled' ? (job.finished_at ?? job.created_at) : job.created_at)}>{when}</span>
      {#if position}<span class="sr-only">{D.position(position)}</span>{/if}
    </span></p>
    {#if problem && job.error}
      <div class="problem mt-3 max-w-2xl" data-testid="problem">
        <p class="flex items-center gap-1.5 font-semibold text-danger"><CircleAlert size={16} class="shrink-0" aria-hidden="true" />{problem.title}</p>
        <p class="mt-0.5 text-ink-2">{#if job.error.code === 'storage_unavailable'}{D.storageText}{' '}<a class="link" href={href.settings()}>{S.storage.open}</a>{:else}{problem.text}{/if}</p>
        <details class="mt-1.5 text-sm text-ink-3">
          <summary class="w-fit hover:text-ink">{D.details}</summary>
          <p class="callno mt-1 rounded-tag bg-sunk px-2 py-1.5 text-xs text-ink-2">{job.error.message} ({D.attempts(job.attempts)})</p>
        </details>
      </div>
    {/if}
  </div>
  <div class="acts"><JobActions {job} quiet /></div>
</article>

<style>
  /* Content, then the actions at the right. On a phone the actions go below the content. */
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.625rem 1rem;
    padding-block: 0.875rem 1rem;
  }
  .placed {
    grid-template-columns: 1.75rem minmax(0, 1fr);
  }
  .place {
    grid-row: span 2;
    padding-top: 1.35rem;
    font-size: 1.125rem;
    line-height: 1.5rem;
    text-align: right;
  }
  .placed .acts {
    grid-column: 2;
  }
  /* A paper in the queue has one small button: it stays at the right, also on a phone. */
  .side {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .side.placed {
    grid-template-columns: 1.75rem minmax(0, 1fr) auto;
  }
  .side .place {
    grid-row: auto;
  }
  .side.placed .acts {
    grid-column: auto;
  }
  .side .acts {
    padding-top: 1.25rem;
  }
  @media (width >= 40rem) {
    .row {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .placed {
      grid-template-columns: 1.75rem minmax(0, 1fr) auto;
    }
    .place {
      grid-row: auto;
    }
    .placed .acts {
      grid-column: auto;
    }
    .acts {
      padding-top: 1.25rem;
    }
  }
  /* A middle dot between the facts of the line. Each fact brings its dot; the one at the start of a line is
     outside the box and cut off, so a wrapped line never starts with a dot. */
  .meta {
    margin-left: -1rem;
  }
  .meta > :global(:not(.sr-only))::before {
    content: '·';
    display: inline-block;
    width: 1rem;
    color: var(--line-strong);
    text-align: center;
  }
  /* The margin of a card that came back: a rule in the danger color, beside the words that say what happened. */
  .problem {
    padding-left: 0.875rem;
    border-left: 2px solid var(--danger-line);
  }
  summary {
    cursor: pointer;
  }
</style>
