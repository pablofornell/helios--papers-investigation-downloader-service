// Search, filters and counts of the library. All of it runs in the browser, so it answers at once.
import type { Job } from './api/types';
import { categoryName, fieldById, FIELDS, fieldOf, type Field } from './arxiv';
import { tex } from './tex';

/** "Erdős" is found with "erdos". */
const fold = (text: string): string => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

const HAY = new WeakMap<Job, string>();
function hayOf(job: Job): string {
  let hay = HAY.get(job);
  if (hay === undefined) {
    const { paper } = job;
    hay = fold([tex(paper.title), ...paper.authors.map(tex), paper.arxiv_id, paper.year, paper.doi, ...paper.categories, ...paper.categories.map(categoryName)].filter(Boolean).join('\n'));
    HAY.set(job, hay);
  }
  return hay;
}

/** Every word must occur somewhere in a paper. */
export function searchJobs(jobs: Job[], text: string): Job[] {
  const words = fold(text.trim()).split(/\s+/).filter(Boolean);
  return words.length ? jobs.filter((job) => words.every((word) => hayOf(job).includes(word))) : jobs;
}

/** Papers from other sites have no field. */
export const NO_FIELD = 'none';
export const fieldIdOf = (job: Job): string => fieldOf(job.paper.primary_category ?? job.paper.categories[0])?.id ?? NO_FIELD;

export const SORTS = ['added', 'newest', 'oldest', 'title', 'author'] as const;
export type LibrarySort = (typeof SORTS)[number];

export interface Filter {
  q: string;
  field: string;
  from: string;
  to: string;
  source: '' | 'arxiv' | 'web';
  sort: LibrarySort;
}

const year = (value: string | null): string => (value && /^\d{4}$/.test(value) ? value : '');

export function readFilter(params: URLSearchParams): Filter {
  const field = params.get('field') ?? '';
  const source = params.get('source');
  const sort = params.get('sort') as LibrarySort;
  return {
    q: params.get('q') ?? '',
    field: field === NO_FIELD || fieldById(field) ? field : '',
    from: year(params.get('from')),
    to: year(params.get('to')),
    source: source === 'arxiv' || source === 'web' ? source : '',
    sort: SORTS.includes(sort) ? sort : 'added',
  };
}

export const writeFilter = (filter: Filter): Record<string, string> => ({ ...filter, sort: filter.sort === 'added' ? '' : filter.sort });

const inYears = (job: Job, { from, to }: Filter): boolean =>
  (!from && !to) || (job.paper.year != null && (!from || job.paper.year >= Number(from)) && (!to || job.paper.year <= Number(to)));

const SORT_TITLE = new WeakMap<Job, string>();
const titleKey = (job: Job): string => {
  let key = SORT_TITLE.get(job);
  if (key === undefined) SORT_TITLE.set(job, (key = fold(tex(job.paper.title)).replace(/^(?:a|an|the)\s+|^[^\p{L}\p{N}]+/u, '')));
  return key;
};
const authorKey = (job: Job): string => fold(job.paper.authors[0]?.trim().split(/\s+/).at(-1) ?? '￿');
const order = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);
const dateOf = (job: Job): string => job.paper.published ?? (job.paper.year == null ? '' : `${job.paper.year}`);

/** The list comes with the last added first. */
function sorted(jobs: Job[], sort: LibrarySort): Job[] {
  if (sort === 'added') return jobs;
  const list = [...jobs];
  if (sort === 'title') return list.sort((a, b) => order(titleKey(a), titleKey(b)));
  if (sort === 'author') return list.sort((a, b) => order(authorKey(a), authorKey(b)) || order(dateOf(b), dateOf(a)));
  // Papers without a date are always last.
  return list.sort((a, b) => {
    const [x, y] = [dateOf(a), dateOf(b)];
    return !x || !y ? order(y, x) : sort === 'newest' ? order(y, x) : order(x, y);
  });
}

export interface YearColumn {
  label: string;
  from: string;
  to: string;
  total: number;
  /** Papers of the chosen field. The same as `total` when there is none. */
  part: number;
  chosen: boolean;
}

export interface FieldBar {
  id: string;
  field: Field | null;
  count: number;
}

export interface View {
  list: Job[];
  years: YearColumn[];
  fields: FieldBar[];
}

const COLUMNS = 36;

/** The list, and the counts for the overview. Each count leaves out its own filter, so the other choices stay visible. */
export function viewOf(jobs: Job[], filter: Filter): View {
  const base = searchJobs(jobs, filter.q).filter((job) => !filter.source || job.paper.source === filter.source);
  const list: Job[] = [];
  const byField = new Map<string, number>();
  const byYear = new Map<number, { total: number; part: number }>();
  for (const job of base) {
    const field = fieldIdOf(job);
    const years = inYears(job, filter);
    const mine = !filter.field || filter.field === field;
    if (years) byField.set(field, (byField.get(field) ?? 0) + 1);
    if (years && mine) list.push(job);
    if (job.paper.year != null) {
      const column = byYear.get(job.paper.year) ?? { total: 0, part: 0 };
      column.total += 1;
      if (mine) column.part += 1;
      byYear.set(job.paper.year, column);
    }
  }

  const years: YearColumn[] = [];
  if (byYear.size) {
    const known = [...byYear.keys()];
    const last = Math.max(...known);
    const oldest = Math.min(...known);
    const first = Math.max(oldest, last - COLUMNS + 1);
    const inRange = (a: number, b: number) => (!filter.from || b >= Number(filter.from)) && (!filter.to || a <= Number(filter.to));
    for (let one = first; one <= last; one += 1) {
      const { total, part } = byYear.get(one) ?? { total: 0, part: 0 };
      years.push({ label: String(one), from: String(one), to: String(one), total, part, chosen: inRange(one, one) });
    }
    if (oldest < first) {
      // Very old papers share one column, or the axis would be mostly empty.
      const old = years[0]!;
      for (const one of known) {
        if (one >= first) continue;
        old.total += byYear.get(one)!.total;
        old.part += byYear.get(one)!.part;
      }
      Object.assign(old, { label: `≤${first}`, from: String(oldest), chosen: inRange(oldest, first) });
    }
  }

  const spectrum = new Map(FIELDS.map((field, i) => [field.id, i]));
  const fields = [...byField]
    .map(([id, count]): FieldBar => ({ id, field: fieldById(id), count }))
    .sort((a, b) => b.count - a.count || (spectrum.get(a.id) ?? 99) - (spectrum.get(b.id) ?? 99));
  if (filter.field && !byField.has(filter.field)) fields.push({ id: filter.field, field: fieldById(filter.field), count: 0 });
  return { list: sorted(list, filter.sort), years, fields };
}
