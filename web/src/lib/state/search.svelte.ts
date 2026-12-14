import { api, ApiError, type SearchQuery } from '../api/client';
import type { Page, Paper, ScholarItem, SortKey } from '../api/types';
import { isCategory } from '../arxiv';
import { session } from './session.svelte';

export const SCOPES = ['q', 'title', 'author', 'abstract'] as const;
export type Scope = (typeof SCOPES)[number];
const SORTS: SortKey[] = ['relevance', 'submitted', 'updated'];

/** A search on arXiv, as the address keeps it. */
export interface Search {
  scope: Scope;
  text: string;
  categories: string[];
  from: string;
  to: string;
  sort: SortKey;
}

export const EMPTY: Search = { scope: 'q', text: '', categories: [], from: '', to: '', sort: 'relevance' };

const year = (value: string | null): string => (value && /^(?:19|20)\d\d$/.test(value) ? value : '');

export function readSearch(params: URLSearchParams): Search {
  const scope = SCOPES.find((one) => params.get(one)) ?? 'q';
  const sort = params.get('sort') as SortKey;
  return {
    scope,
    text: params.get(scope) ?? '',
    categories: (params.get('category') ?? '').split(',').filter(isCategory),
    from: year(params.get('from')),
    to: year(params.get('to')),
    sort: SORTS.includes(sort) ? sort : 'relevance',
  };
}

/** The same names in the address and in the API. */
export const writeSearch = (search: Search): Record<string, string> => ({
  [search.scope]: search.text.trim(),
  category: search.categories.join(','),
  from: search.from,
  to: search.to,
  sort: search.sort === 'relevance' ? '' : search.sort,
});

/** arXiv needs words or a category. Years alone are not a search. */
export const canSearch = (search: Search): boolean => Boolean(search.text.trim() || search.categories.length);

/** A list that grows. It lives outside the page, so Back from a paper shows the same list at once. */
export class Listing<T, Q extends { start?: number }> {
  items = $state.raw<T[]>([]);
  total = $state<number | null>(null);
  next = $state<number | null>(null);
  status = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
  more = $state<'idle' | 'loading' | 'error'>('idle');
  error = $state.raw<ApiError | null>(null);
  moreError = $state.raw<ApiError | null>(null);

  #key = '';
  #loadedAt = 0;
  #abort: AbortController | null = null;
  #query: Q | null = null;

  constructor(
    readonly ask: (query: Q, signal: AbortSignal) => Promise<Page<T>>,
    readonly keyOf: (item: T) => string,
  ) {}

  async load(query: Q, force = false): Promise<void> {
    const key = JSON.stringify(query);
    const fresh = Date.now() - this.#loadedAt < 30 * 60_000;
    if (!force && key === this.#key && (this.status === 'loading' || (this.status === 'ready' && fresh))) return;
    this.#abort?.abort();
    const abort = new AbortController();
    this.#abort = abort;
    this.#key = key;
    this.#query = query;
    this.items = [];
    this.total = null;
    this.next = null;
    this.status = 'loading';
    this.more = 'idle';
    this.error = null;
    try {
      const page = await this.ask(query, abort.signal);
      if (abort !== this.#abort) return;
      this.#add(page);
      this.status = 'ready';
      this.#loadedAt = Date.now();
    } catch (error) {
      if (abort !== this.#abort || !(error instanceof ApiError)) return;
      this.error = error;
      this.status = 'error';
    }
  }

  /** Each paper once. The list can move between two pages. */
  #add(page: Page<T>): void {
    const known = new Set(this.items.map(this.keyOf));
    this.items = [...this.items, ...page.items.filter((item) => !known.has(this.keyOf(item)))];
    this.total = page.total ?? this.total;
    this.next = page.next_start;
  }

  async loadMore(): Promise<void> {
    if (this.next == null || !this.#query || this.more === 'loading') return;
    const abort = this.#abort;
    this.more = 'loading';
    this.moreError = null;
    try {
      const page = await this.ask({ ...this.#query, start: this.next }, abort!.signal);
      if (abort !== this.#abort) return;
      this.#add(page);
      this.more = 'idle';
    } catch (error) {
      if (abort !== this.#abort || !(error instanceof ApiError)) return;
      this.moreError = error;
      this.more = 'error';
    }
  }

  /** The user does not want to wait any more. */
  cancel(): void {
    this.#abort?.abort();
    this.#abort = null;
    this.#key = '';
    this.status = 'idle';
  }
}

export const arxiv = new Listing<Paper, SearchQuery>(
  (query, signal) => api.search(query, signal),
  (paper) => paper.key,
);

export interface ScholarQuery {
  q: string;
  from?: string;
  to?: string;
  start?: number;
}

export const scholar = new Listing<ScholarItem, ScholarQuery>(
  async (query, signal) => {
    try {
      return await api.scholar(query, signal);
    } finally {
      // Only the settings say how many searches are left.
      if (!signal.aborted) void session.loadSettings();
    }
  },
  (item) => [item.title, item.year, item.page_url, item.pdf_url].join('\n'),
);

/** The same search on the Scholar site, for a new tab of the browser. */
export function scholarUrl(query: ScholarQuery): string {
  const params = new URLSearchParams({ q: query.q });
  if (query.from) params.set('as_ylo', query.from);
  if (query.to) params.set('as_yhi', query.to);
  return `https://scholar.google.com/scholar?${params}`;
}
