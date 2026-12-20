<script lang="ts">
  import { percent } from '../format';
  import { countdown } from '../state/countdown.svelte';
  import { live } from '../state/live.svelte';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';
  import { tex } from '../tex';
  import SignatureProgress from './SignatureProgress.svelte';

  // The queue as one small index card in the rail. Nothing when nothing waits.
  const wait = countdown(() => live.queue.next_start_at);
  const job = $derived(live.running ?? live.queued[0] ?? null);
  const pct = $derived(live.running ? percent(live.running.done_bytes, live.running.total_bytes) : 0);
  const line = $derived(
    live.running
      ? live.running.wait_reason
        ? S.wait[live.running.wait_reason].short
        : pct == null
          ? S.jobState.running
          : S.downloads.runningPct(pct)
      : live.queue.paused
        ? S.downloads.pausedShort
        : wait.seconds > 0
          ? S.downloads.nextIn(wait.seconds)
          : S.downloads.startsSoon,
  );
</script>

{#if job}
  <a href={href.downloads()} class="now card block px-3 pt-2.5 pb-3" data-testid="now-running">
    <p class="nums text-xs font-semibold text-ink-2">{line}</p>
    <p class="title mt-1 mb-2.5 line-clamp-2 text-sm leading-snug">{tex(job.paper.title)}</p>
    <SignatureProgress paper={job.paper} value={live.running ? (pct == null ? null : pct / 100) : 0} class="h-3" />
  </a>
{/if}

<style>
  .now {
    transition:
      border-color 120ms,
      box-shadow 120ms;
  }
  .now:hover {
    border-color: var(--line-strong);
    box-shadow: var(--shadow-lift);
  }
</style>
