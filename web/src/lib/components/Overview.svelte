<script lang="ts">
  import { NO_FIELD, type Filter, type View, type YearColumn } from '../library';
  import { S } from '../strings';

  // The collection in two charts that are also its filters: papers by year, and papers by field.
  let { view, filter, onchange }: { view: View; filter: Filter; onchange: (patch: Partial<Filter>) => void } = $props();
  const T = S.library;
  const FEW = 7;

  let all = $state(false);
  let tip = $state<number | null>(null);

  const max = $derived(Math.max(1, ...view.years.map((column) => column.total)));
  /** Only the highest column has its number. The others have it in the tip. */
  const peak = $derived(view.years.findLastIndex((column) => column.total === max));
  const maxField = $derived(Math.max(1, ...view.fields.map((bar) => bar.count)));
  const bars = $derived(all || view.fields.length <= FEW + 1 ? view.fields : view.fields.slice(0, FEW));
  const ranged = $derived(Boolean(filter.from || filter.to));
  const hue = $derived(view.fields.find((bar) => bar.id === filter.field)?.field?.hue ?? null);
  /** Labels with room between them: the last year always has one. */
  const step = $derived(view.years.length > 24 ? 5 : view.years.length > 12 ? 3 : view.years.length > 7 ? 2 : 1);

  function choose(column: YearColumn, range: boolean) {
    if (range && ranged) {
      const years = [filter.from || column.from, filter.to || column.to, column.from, column.to].sort();
      onchange({ from: years[0]!, to: years.at(-1)! });
    } else if (filter.from === column.from && filter.to === column.to) onchange({ from: '', to: '' });
    else onchange({ from: column.from, to: column.to });
  }
  const told = (column: YearColumn) =>
    T.yearBar(column.label, column.part) + (column.part !== column.total ? ` (${column.total.toLocaleString('en')})` : '');
</script>

<section class="card grid overflow-hidden xl:grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)]" aria-label={T.overview} data-testid="overview">
  <figure class="min-w-0 px-5 pt-4 pb-4 md:px-6">
    <figcaption class="flex items-baseline justify-between gap-3"><h2 class="label-caps">{T.byYear}</h2><span class="hint truncate max-lg:hidden">{T.yearHint}</span></figcaption>
    <div class="plot relative mt-6" class:hued={hue != null} style:--h={hue} role="group" aria-label={T.byYear}>
      <div class="columns" style:--n={view.years.length}>
        {#each view.years as column, i (column.label)}
          <button
            type="button"
            class="column"
            aria-label={told(column)}
            aria-pressed={ranged && column.chosen}
            onclick={(event) => choose(column, event.shiftKey)}
            onpointerenter={() => (tip = i)}
            onpointerleave={() => (tip = null)}
            onfocus={() => (tip = i)}
            onblur={() => (tip = null)}
          >
            {#if column.total}
              {#if i === peak}<span class="nums top text-2xs text-ink-3" aria-hidden="true">{max.toLocaleString('en')}</span>{/if}
              <span class={['bar', ranged && column.chosen && 'on', !column.chosen && 'off']} style:height="{(column.total / max) * 100}%">
                {#if filter.field}<span class="part" style:height="{(column.part / column.total) * 100}%"></span>{/if}
              </span>
            {/if}
          </button>
        {/each}
      </div>
      <div class="columns labels nums text-2xs text-ink-3" style:--n={view.years.length} aria-hidden="true">
        {#each view.years as column, i (column.label)}
          <span>{#if (view.years.length - 1 - i) % step === 0}<b>{column.label}</b>{/if}</span>
        {/each}
      </div>
      {#if tip != null && view.years[tip]}
        <span class="tip nums" style:left="{Math.min(88, Math.max(12, ((tip + 0.5) / view.years.length) * 100))}%" aria-hidden="true">{told(view.years[tip]!)}</span>
      {/if}
    </div>
  </figure>

  <figure class="min-w-0 border-t border-line px-5 pt-4 pb-3 md:px-6 xl:border-t-0 xl:border-l">
    <figcaption><h2 class="label-caps">{T.byField}</h2></figcaption>
    <ul class="mt-2.5">
      {#each bars as bar (bar.id)}
        {@const name = bar.field?.name ?? T.noField}
        {@const on = filter.field === bar.id}
        <li class={bar.field ? 'hued' : 'hued-none'} style:--h={bar.field?.hue}>
          <button type="button" class={['field', filter.field && !on && 'quiet']} aria-pressed={on} aria-label={T.fieldBar(name, bar.count)} onclick={() => onchange({ field: on ? '' : bar.id === NO_FIELD ? NO_FIELD : bar.id })}>
            <span class={['truncate text-left', on && 'font-semibold text-ink']}>{bar.field?.short ?? T.noField}</span>
            <span class="track"><span class="meter" style:width="{Math.max(2, (bar.count / maxField) * 100)}%"></span></span>
            <span class={['nums text-right', on ? 'font-semibold text-ink' : 'text-ink-2']}>{bar.count.toLocaleString('en')}</span>
          </button>
        </li>
      {/each}
    </ul>
    {#if view.fields.length > FEW + 1}<button type="button" class="btn btn-ghost btn-sm mt-1 -ml-2.5" aria-expanded={all} onclick={() => (all = !all)}>{all ? T.lessFields : T.moreFields(view.fields.length - FEW)}</button>{/if}
  </figure>
</section>

<style>
  /* The years: thin columns in quiet ink on one base line, like the pencil marks of a count. */
  .columns {
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    height: 7rem;
    border-bottom: 1px solid var(--line-strong);
  }
  .column {
    position: relative;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    height: 100%;
    padding: 0 1px;
    border-radius: 2px 2px 0 0;
  }
  .column:hover {
    background: color-mix(in oklab, var(--raised) 70%, transparent);
  }
  .column:focus-visible {
    outline-offset: -2px;
  }
  .top {
    position: absolute;
    bottom: calc(100% + 0.125rem);
    white-space: nowrap;
  }
  .bar {
    position: relative;
    width: 100%;
    max-width: 0.75rem;
    min-height: 2px;
    overflow: hidden;
    border-radius: 2px 2px 0 0;
    background: var(--ink-3);
    transition: background-color 120ms;
  }
  .column:hover .bar {
    background: var(--ink-2);
  }
  .bar.on {
    background: var(--ink);
  }
  /* With a field, the whole column is quiet and the share of the field has its hue. */
  .bar:has(.part),
  .bar.off {
    background: var(--line-strong);
  }
  .part {
    position: absolute;
    inset: auto 0 0;
    background: var(--hued-solid, var(--ink-2));
    forced-color-adjust: none;
  }
  .bar.off .part {
    opacity: 0.45;
  }
  .labels {
    height: 1.25rem;
    border: 0;
  }
  .labels span {
    display: flex;
    justify-content: center;
    padding-top: 0.25rem;
    white-space: nowrap;
  }
  .labels b {
    font-weight: 400;
  }
  .tip {
    position: absolute;
    bottom: calc(100% - 0.25rem);
    padding: 0.15rem 0.5rem;
    border-radius: var(--radius-tag);
    background: var(--ink);
    color: var(--bg);
    font-size: 0.8125rem;
    font-weight: 600;
    white-space: nowrap;
    transform: translateX(-50%);
    pointer-events: none;
  }
  /* The fields: a ruled index, name, a thin gauge in the hue of the field, the count. */
  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(2.5rem, 45%) 2.75rem;
    align-items: center;
    gap: 0.875rem;
    width: calc(100% + 0.75rem);
    min-height: 1.875rem;
    padding: 0 0.375rem;
    margin-left: -0.375rem;
    border-radius: var(--radius-tag);
    color: var(--ink);
    font-size: 0.875rem;
  }
  .field:hover {
    background: color-mix(in oklab, var(--raised) 70%, transparent);
  }
  .field.quiet {
    color: var(--ink-3);
  }
  .track {
    display: block;
    height: 0.3125rem;
    border-radius: 999px;
    background: color-mix(in oklab, var(--line) 70%, transparent);
  }
  .meter {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--hued-solid);
    forced-color-adjust: none;
  }
  .quiet .meter {
    opacity: 0.35;
  }
</style>
