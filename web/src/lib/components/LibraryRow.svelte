<script lang="ts">
  import BookOpen from '@lucide/svelte/icons/book-open';
  import type { Job } from '../api/types';
  import { relative } from '../format';
  import { hostOf } from '../paperref';
  import type { Place } from '../reading';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';
  import { tex } from '../tex';
  import FieldTag from './FieldTag.svelte';
  import Signature from './Signature.svelte';

  let {
    job,
    place,
    table,
    chosen,
    onchoose,
  }: { job: Job; place: Place | undefined; table: boolean; chosen: boolean; onchoose: (on: boolean, range: boolean) => void } = $props();
  const T = S.library;
  const title = $derived(tex(job.paper.title));
  const authors = $derived(job.paper.authors.slice(0, table ? 1 : 6).map(tex).join(', ') + (job.paper.authors.length > (table ? 1 : 6) ? ` ${S.paper.etAl}` : ''));
  const read = $derived(place && place.page > 1 ? (place.page >= place.pages ? T.finished : T.placeShort(Math.round((place.page / place.pages) * 100))) : '');
  const category = $derived(job.paper.primary_category);
</script>

{#snippet box()}
  <label class="flex size-8 shrink-0 items-center justify-center rounded-ctl hover:bg-raised"><input type="checkbox" class="size-4.5" checked={chosen} aria-label={T.selectOf(title)} onclick={(event) => onchoose(event.currentTarget.checked, event.shiftKey)} /></label>
{/snippet}

{#if table}
  <article class={['row table h-full items-center gap-x-3 border-b border-line', chosen && 'bg-raised']} aria-label={title} data-testid="library-row">
    {@render box()}
    <Signature paper={job.paper} class="h-full w-2 rounded-none!" />
    <h3 class="title min-w-0 truncate text-[0.9375rem]"><a class="hover:underline" href={href.job(job.id)}>{title}</a></h3>
    <span class="truncate text-sm text-ink-2 max-md:hidden">{authors}</span>
    <span class="nums text-sm text-ink-2">{job.paper.year ?? '–'}</span>
    <span class="truncate text-sm text-ink-2 max-md:hidden">{#if category}<FieldTag {category} />{:else}{hostOf(job.paper.pdf_url)}{/if}</span>
    <span class="truncate text-sm text-ink-3 max-lg:hidden">{relative(job.finished_at)}</span>
    <a class="btn btn-ghost btn-icon btn-sm" href={href.read(job.id)} aria-label={S.paper.readOf(title)} title={read || S.paper.read}><BookOpen size={16} aria-hidden="true" /></a>
  </article>
{:else}
  <article class={['row grid h-full grid-cols-[auto_auto_minmax(0,1fr)] gap-x-3 border-b border-line py-3.5 sm:grid-cols-[auto_auto_minmax(0,1fr)_auto] sm:gap-x-4', chosen && 'bg-raised']} aria-label={title} data-testid="library-row">
    <span class="-mt-0.5">{@render box()}</span>
    <Signature paper={job.paper} class="w-3 self-stretch" />
    <div class="flex min-w-0 flex-col">
      <h3 class="title text-[1.0625rem] leading-[1.4rem] max-sm:line-clamp-2 sm:truncate" {title}><a class="hover:underline" href={href.job(job.id)}>{title}</a></h3>
      <p class="truncate text-sm text-ink-2">{authors}</p>
      <p class="nums mt-auto flex min-w-0 items-center gap-x-3.5 text-sm whitespace-nowrap text-ink-3">
        <span>{job.paper.year ?? T.undated}</span>
        {#if category}<FieldTag {category} named class="min-w-0 max-sm:max-w-36" />{:else}<span class="truncate">{hostOf(job.paper.pdf_url)}</span>{/if}
        <span class="max-md:hidden">{S.downloads.addedWhen(relative(job.finished_at))}</span>
        {#if read}<span class="font-medium text-ink-2 max-sm:hidden">{read}</span>{/if}
        <a class="ml-auto inline-flex items-center gap-1 font-semibold text-ink underline decoration-line-strong underline-offset-3 sm:hidden" href={href.read(job.id)} aria-label={S.paper.readOf(title)}>{S.paper.read}</a>
      </p>
    </div>
    <a class="btn self-center max-sm:hidden" href={href.read(job.id)} aria-label={S.paper.readOf(title)}><BookOpen size={16} aria-hidden="true" />{S.paper.read}</a>
  </article>
{/if}

<style>
  .table {
    display: grid;
    grid-template-columns: auto auto minmax(0, 1fr) 2.5rem auto;
  }
  @media (width >= 48rem) {
    .table {
      grid-template-columns: auto auto minmax(0, 1fr) 9rem 2.75rem 8rem auto;
    }
  }
  @media (width >= 64rem) {
    .table {
      grid-template-columns: auto auto minmax(0, 1fr) 10rem 2.75rem 8rem 7rem auto;
    }
  }
</style>
