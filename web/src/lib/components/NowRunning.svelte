<script lang="ts">
  import { percent } from '../format';
  import { countdown } from '../state/countdown.svelte';
  import { live } from '../state/live.svelte';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';
  import { tex } from '../tex';
  import SignatureProgress from './SignatureProgress.svelte';

  // The queue in one small box of the rail. Nothing when nothing waits.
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
  <a href={href.downloads()} class="block rounded-card border border-line bg-surface p-3 hover:border-line-strong" data-testid="now-running">
    <p class="nums text-xs font-semibold text-ink-2">{line}</p>
    <p class="title mt-0.5 mb-2 line-clamp-2 text-sm leading-snug">{tex(job.paper.title)}</p>
    <SignatureProgress paper={job.paper} value={live.running ? (pct ?? 0) / 100 : 0} class="h-2" />
  </a>
{/if}
