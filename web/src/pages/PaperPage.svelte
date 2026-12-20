<script lang="ts">
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';
  import { untrack } from 'svelte';
  import { api, ApiError } from '../lib/api/client';
  import type { Paper } from '../lib/api/types';
  import ErrorState from '../lib/components/ErrorState.svelte';
  import PaperView from '../lib/components/PaperView.svelte';
  import { live } from '../lib/state/live.svelte';
  import { href } from '../lib/state/router.svelte';
  import { arxiv } from '../lib/state/search.svelte';
  import { S } from '../lib/strings';

  // A paper by its arXiv id, or by its job. A job keeps everything on the server, so its page asks arXiv nothing.
  let { ref = null, jobId = null }: { ref?: string | null; jobId?: string | null } = $props();

  /** The list that the user came from has it already: show it at once and ask nobody. */
  const known = untrack(() =>
    ref ? (arxiv.items.find((paper) => paper.abstract && (`${paper.arxiv_id}v${paper.version}` === ref || paper.arxiv_id === ref)) ?? null) : null,
  );
  let paper = $state.raw<Paper | null>(known);
  let error = $state.raw<ApiError | null>(null);
  let attempt = $state(0);

  $effect(() => {
    void attempt;
    if (known) return;
    const abort = new AbortController();
    error = null;
    (jobId ? api.job(jobId, abort.signal).then((job) => job.paper) : api.paper(ref!, abort.signal)).then(
      (found) => (paper = found),
      (cause) => {
        if (abort.signal.aborted) return;
        if (!(cause instanceof ApiError)) throw cause;
        error = cause;
      },
    );
    return () => abort.abort();
  });

  const listed = $derived(jobId ? live.byId(jobId) : null);
  // The list of jobs has all but the abstract. It is enough to start with.
  const shown = $derived(paper ?? listed?.paper ?? null);
  const job = $derived(listed ?? (shown ? live.jobOf(shown) : null));
</script>

<svelte:head>{#if shown}<meta name="paper" content={shown.key} />{/if}</svelte:head>
<div class="frame pt-6 pb-16">
  <a class="-ml-1 mb-4 inline-flex min-h-8 items-center gap-1.5 rounded-ctl px-1 text-sm font-medium text-ink-2 hover:text-ink hover:underline hover:decoration-line-strong hover:underline-offset-3" href={jobId ? href.library() : href.discover()} onclick={(event) => {
    // Back to the same list and place, when there is one.
    if (!jobId && known && history.length > 1) { event.preventDefault(); event.stopPropagation(); history.back(); }
  }}><ArrowLeft size={15} aria-hidden="true" />{jobId ? S.nav.library : known ? S.paper.backToResults : S.nav.discover}</a>
  {#if shown}
    <PaperView paper={shown} {job} abstractFailed={Boolean(error)} />
  {:else if error}
    <h1 tabindex="-1" class="sr-only">{S.paper.notFoundTitle}</h1>
    {#if error.code === 'paper_not_found' || error.code === 'not_found'}
      <ErrorState {error} title={S.paper.notFoundTitle} text={jobId ? S.paper.noJobText : S.paper.notFoundText(ref!)}><a class="btn btn-primary" href={jobId ? href.library() : href.discover()}>{jobId ? S.paper.toLibrary : S.paper.toSearch}</a></ErrorState>
    {:else}
      <ErrorState {error} onretry={() => (attempt += 1)} />
    {/if}
  {:else}
    <!-- The shape of the card that comes. -->
    <div class="card" role="status" data-testid="skeletons">
      <h1 tabindex="-1" class="sr-only">{S.paper.loading}</h1>
      <div class="mx-5 flex gap-1.5 pt-1.5 sm:mx-8" aria-hidden="true">{#each Array.from({ length: 16 }, (_, i) => i) as i (i)}<span class="size-1.5 rounded-full bg-raised"></span>{/each}</div>
      <div class="card-rule px-5 pt-5 pb-7 sm:px-8">
        <div class="skeleton h-4 w-28"></div>
        <div class="mt-4 max-w-2xl space-y-2.5"><div class="skeleton h-8 w-full"></div><div class="skeleton h-8 w-2/3"></div></div>
        <div class="skeleton mt-4 h-4 w-1/2"></div>
        <p class="mt-5 text-sm text-ink-3">{jobId ? S.common.loading : S.waiting.text.arxiv}</p>
      </div>
      <div class="max-w-2xl space-y-3 px-5 py-7 sm:px-8">{#each [100, 96, 99, 91, 60] as width, i (i)}<div class="skeleton h-4" style:width="{width}%"></div>{/each}</div>
    </div>
  {/if}
</div>
