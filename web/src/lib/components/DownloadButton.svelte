<script lang="ts">
  import ArrowDownToLine from '@lucide/svelte/icons/arrow-down-to-line';
  import BookOpen from '@lucide/svelte/icons/book-open';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import ListOrdered from '@lucide/svelte/icons/list-ordered';
  import type { Job, NewItem } from '../api/types';
  import { percent } from '../format';
  import { adder } from '../state/adder.svelte';
  import { live } from '../state/live.svelte';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';
  import Spinner from './Spinner.svelte';

  // One click to download. Afterwards the same place says where the paper is.
  let {
    id,
    item,
    job,
    title,
    version = null,
    large = false,
    primary = false,
    class: extra = '',
  }: {
    /** Any name of the paper that stays the same. */
    id: string;
    item: NewItem;
    job: Job | null;
    title: string;
    /** The version on the screen. Another one in the library does not hide the button. */
    version?: number | null;
    large?: boolean;
    primary?: boolean;
    /** A fixed width, so the button stays the same size in every state. */
    class?: string;
  } = $props();

  const size = $derived(large ? 'btn-lg w-full' : extra);
  const other = $derived(job?.state === 'done' && version != null && job.paper.version != null && job.paper.version < version ? job.paper.version : null);
  const pending = $derived(adder.pending.has(id));
  const pct = $derived(job ? percent(job.done_bytes, job.total_bytes) : null);
</script>

{#if job && !other}
  {#if job.state === 'done'}
    <a class={['btn', size, primary && 'btn-primary']} href={href.read(job.id)} aria-label={S.paper.readOf(title)}><BookOpen size={16} aria-hidden="true" />{S.paper.read}</a>
  {:else if job.state === 'failed'}
    <a class={['btn btn-danger', size]} href={href.downloads(job.id)} aria-label={S.paper.failedOf(title)}><CircleAlert size={16} aria-hidden="true" />{S.paper.failed}</a>
  {:else}
    <a class={['btn nums relative overflow-hidden', size]} href={href.downloads(job.id)} aria-label={job.state === 'running' ? S.paper.runningOf(title) : S.paper.queuedOf(title)}>
      {#if job.state === 'running'}<Spinner size={15} />{pct == null ? S.jobState.running : S.paper.runningPct(pct)}{:else}<ListOrdered size={16} aria-hidden="true" />{S.jobState.queued}{/if}
      <!-- The progress rule along the lower edge. The number is beside it in words. -->
      {#if job.state === 'running' && pct != null}<span class="rule" aria-hidden="true"><span style:width="{pct}%"></span></span>{/if}
    </a>
  {/if}
{:else}
  <button
    type="button"
    class={['btn', size, primary && 'btn-primary']}
    aria-disabled={pending}
    aria-label={other ? S.paper.downloadVersionOf(version!, title) : S.paper.downloadOf(title)}
    title={live.ready ? undefined : S.add.setUpFirst}
    onclick={() => !pending && void adder.add([{ key: id, item }])}
  >
    {#if pending}<Spinner size={15} />{S.paper.adding}{:else}<ArrowDownToLine size={16} aria-hidden="true" />{other ? S.paper.downloadVersion(version!) : S.paper.download}{/if}
  </button>
{/if}

<style>
  .rule {
    forced-color-adjust: none;
    position: absolute;
    inset: auto 0 0;
    height: 2px;
    background: var(--line);
  }
  .rule > span {
    display: block;
    height: 100%;
    background: var(--stamp);
    transition: width 500ms linear;
  }
</style>
