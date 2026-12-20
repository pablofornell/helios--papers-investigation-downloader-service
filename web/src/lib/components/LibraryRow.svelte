<script lang="ts">
  import BookOpen from '@lucide/svelte/icons/book-open';
  import type { Job } from '../api/types';
  import { fullDate, relative } from '../format';
  import { hostOf } from '../paperref';
  import type { Place } from '../reading';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';
  import { tex } from '../tex';
  import FieldTag from './FieldTag.svelte';
  import Signature from './Signature.svelte';

  // One paper of the library. As a list: the head of its index card (title, authors, then its call number with the
  // notches of its edge, year, field and when it came). Compact: one line of a table, whose head is `.lib-cols`.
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
  const host = $derived(hostOf(job.paper.pdf_url));
</script>

{#snippet box()}
  <label class="flex size-8 shrink-0 items-center justify-center rounded-ctl hover:bg-raised"><input type="checkbox" class="size-4.5" checked={chosen} aria-label={T.selectOf(title)} onclick={(event) => onchoose(event.currentTarget.checked, event.shiftKey)} /></label>
{/snippet}

{#if table}
  <article class={['row lib-cols h-full border-b border-line', chosen && 'chosen']} aria-label={title} data-testid="library-row">
    {@render box()}
    <span class="callno truncate text-xs text-ink-3 max-2xl:hidden">{job.paper.arxiv_id ?? ''}</span>
    <h3 class="title min-w-0 truncate text-[0.9375rem]" {title}><a class="hover:underline hover:decoration-line-strong hover:underline-offset-4" href={href.job(job.id)}>{title}</a></h3>
    <span class="truncate text-sm text-ink-2 max-lg:hidden">{authors}</span>
    <span class="nums text-sm text-ink-2">{job.paper.year ?? '–'}</span>
    <span class="flex min-w-0 text-sm text-ink-2 max-md:hidden">{#if category}<FieldTag {category} />{:else}<span class="truncate">{host}</span>{/if}</span>
    <span class="truncate text-sm text-ink-3 max-xl:hidden" title={fullDate(job.finished_at)}>{relative(job.finished_at)}</span>
    <a class="btn btn-ghost btn-icon btn-sm" href={href.read(job.id)} aria-label={S.paper.readOf(title)} title={read || S.paper.read}><BookOpen size={16} aria-hidden="true" /></a>
  </article>
{:else}
  <article class={['row card-row h-full border-b border-line', chosen && 'chosen']} aria-label={title} data-testid="library-row">
    <span class="pt-1">{@render box()}</span>
    <div class="flex min-w-0 flex-col">
      <h3 class="title text-[1.0625rem] leading-[1.4rem] max-sm:line-clamp-2 sm:truncate" {title}><a class="hover:underline hover:decoration-line-strong hover:underline-offset-4" href={href.job(job.id)}>{title}</a></h3>
      <p class="truncate text-sm text-ink-2">{authors}</p>
      <p class="meta nums mt-auto flex min-w-0 items-center text-sm whitespace-nowrap text-ink-3">
        {#if job.paper.arxiv_id}<span class="flex shrink-0 items-center gap-2.5 max-sm:hidden"><span class="callno text-xs">{job.paper.arxiv_id}</span><span class="max-xl:hidden"><Signature paper={job.paper} direction="right" class="h-3 w-36" /></span></span>{/if}
        <span class="year shrink-0">{job.paper.year ?? T.undated}</span>
        {#if category}<span class="flex min-w-0 items-center"><FieldTag {category} named class="max-w-full max-lg:hidden" /><FieldTag {category} class="max-w-full lg:hidden" /></span>{:else}<span class="truncate">{host}</span>{/if}
        <span class="shrink-0 max-md:hidden" title={fullDate(job.finished_at)}>{S.downloads.addedWhen(relative(job.finished_at))}</span>
        {#if read}<span class="shrink-0 font-medium text-ink-2 max-sm:hidden">{read}</span>{/if}
        <a class="read-link ml-auto shrink-0 font-semibold text-ink underline decoration-line-strong underline-offset-3 sm:hidden" href={href.read(job.id)} aria-label={S.paper.readOf(title)}>{S.paper.read}</a>
      </p>
    </div>
    <a class="btn btn-sm self-center max-sm:hidden" href={href.read(job.id)} aria-label={S.paper.readOf(title)}><BookOpen size={15} aria-hidden="true" />{S.paper.read}</a>
  </article>
{/if}

<style>
  .row {
    transition: background-color 120ms;
  }
  .row:hover {
    background: color-mix(in oklab, var(--raised) 40%, transparent);
  }
  .row.chosen {
    background: var(--raised);
  }
  .card-row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: 0.75rem;
    padding: 0.875rem 0.25rem 0.875rem 0;
  }
  @media (width >= 40rem) {
    .card-row {
      grid-template-columns: auto minmax(0, 1fr) auto;
      column-gap: 1rem;
      padding-right: 0.5rem;
    }
  }
  /* Facts with a middle dot between them. The link to read, on a phone, has none. */
  .meta {
    column-gap: 0.5rem;
  }
  .meta > :global(*:not(:first-child, .read-link))::before {
    content: '·';
    margin-right: 0.5rem;
    color: var(--line-strong);
  }
  /* On a phone the call number is hidden, so the year comes first. */
  @media (width < 40rem) {
    .meta > .year::before {
      content: none;
    }
  }
  /* The columns of the compact table and of its head in the library page. */
  :global(.lib-cols) {
    display: grid;
    grid-template-columns: 2rem minmax(0, 1fr) 2.75rem 2rem;
    align-items: center;
    column-gap: 0.75rem;
  }
  @media (width >= 48rem) {
    :global(.lib-cols) {
      grid-template-columns: 2rem minmax(0, 1fr) 2.75rem 8rem 2rem;
    }
  }
  @media (width >= 64rem) {
    :global(.lib-cols) {
      grid-template-columns: 2rem minmax(0, 1fr) 9rem 2.75rem 8rem 2rem;
    }
  }
  @media (width >= 80rem) {
    :global(.lib-cols) {
      grid-template-columns: 2rem minmax(0, 1fr) 10rem 2.75rem 8.5rem 7rem 2rem;
    }
  }
  @media (width >= 96rem) {
    :global(.lib-cols) {
      grid-template-columns: 2rem 6.5rem minmax(0, 1fr) 11rem 2.75rem 9rem 7rem 2rem;
    }
  }
</style>
