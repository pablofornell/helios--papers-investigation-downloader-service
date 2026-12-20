<script lang="ts">
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import X from '@lucide/svelte/icons/x';
  import { tick, untrack } from 'svelte';
  import { cancelJob, clearJobs } from '../actions';
  import type { Job } from '../api/types';
  import { jobFocus } from '../jobfocus';
  import { live } from '../state/live.svelte';
  import { S } from '../strings';
  import { tex } from '../tex';

  // In a list the buttons are quiet; only the running paper has framed ones. Retry is never the stamp: a page of
  // failures would be a page of main actions.
  let { job, quiet = false }: { job: Job; quiet?: boolean } = $props();
  const A = S.downloads.actions;
  const title = $derived(tex(job.paper.title));
  const busy = $derived(live.busy.has(job.id));
  let box: HTMLElement | undefined;

  // A new state brings other buttons, often in another section of the page. Keep the focus with them.
  $effect(() => {
    void job.state;
    const id = untrack(() => job.id);
    untrack(() => void tick().then(() => jobFocus.restore(id, box)));
  });
  $effect(() => {
    const id = untrack(() => job.id);
    return () => jobFocus.gone(id);
  });

  const waits = $derived(job.state === 'queued' || job.state === 'running');
</script>

<!-- While a request runs, the buttons stay focusable: a disabled button would lose the focus. -->
<div bind:this={box} class="flex flex-wrap items-center gap-1.5" role="group" aria-label={S.downloads.actionsOf(title)} onfocusin={(event) => jobFocus.enter(job.id, event)} onfocusout={(event) => jobFocus.leave(event)}>
  {#if waits}
    <button type="button" class={['btn btn-sm', quiet && 'btn-ghost']} aria-disabled={busy} data-action="cancel" aria-label={S.downloads.actionOn(A.cancel, title)} onclick={() => !busy && void cancelJob(job)}><X size={15} aria-hidden="true" /><span class={quiet ? 'max-sm:sr-only' : ''}>{A.cancel}</span></button>
  {:else if job.state !== 'done'}
    <button type="button" class="btn btn-sm" aria-disabled={busy} data-action="retry" aria-label={S.downloads.actionOn(A.retry, title)} onclick={() => !busy && void live.act(job, 'retry')}><RotateCcw size={15} aria-hidden="true" />{A.retry}</button>
    <button type="button" class="btn btn-sm btn-ghost" aria-disabled={busy} data-action="remove" aria-label={S.downloads.actionOn(A.clear, title)} onclick={() => !busy && void clearJobs([job])}><Trash2 size={15} aria-hidden="true" />{A.clear}</button>
  {/if}
</div>
