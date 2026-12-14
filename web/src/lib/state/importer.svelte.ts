import { api, ApiError } from '../api/client';
import type { ImportEntry, NewItem } from '../api/types';
import { createAll, tell } from './adder.svelte';
import { live } from './live.svelte';

/**
 * ready: PIDS knows where the file is. missing: no file yet. looking: it asks arXiv now. none: arXiv does not have it.
 * added: the download is in the queue. refused: the server did not take it.
 */
export type RowState = 'ready' | 'missing' | 'looking' | 'none' | 'added' | 'refused';

export interface Row {
  id: number;
  entry: ImportEntry;
  /** The title that the download gets. The user can write one when the source has none. */
  title: string;
  state: RowState;
  /** The arXiv paper was found by its title, not given by the source. */
  found: boolean;
  chosen: boolean;
  /** The code of the server when the state is `refused`. */
  problem: string | null;
}

export const jobOfRow = (row: Row) =>
  row.entry.arxiv_id ? live.jobOfArxiv(row.entry.arxiv_id) : row.entry.pdf_url ? live.jobOfPdf(row.entry.pdf_url) : null;

const sleep = (ms: number, signal: AbortSignal) =>
  new Promise<void>((resolve) => {
    const timer = setTimeout(resolve, ms);
    signal.addEventListener('abort', () => {
      clearTimeout(timer);
      resolve();
    });
  });

/** The import lives outside its page, so the user can look at something else while it works. */
class Importer {
  text = $state('');
  rows = $state<Row[]>([]);
  ignored = $state(0);
  reading = $state(false);
  error = $state.raw<ApiError | null>(null);
  /** The search on arXiv for entries without a file. */
  looking = $state.raw<{ done: number; total: number; found: number } | null>(null);
  lookError = $state.raw<ApiError | null>(null);
  /** The result of the last search, until the next one. */
  looked = $state.raw<{ total: number; found: number; stopped: boolean } | null>(null);
  sending = $state.raw<{ done: number; total: number } | null>(null);
  #next = 1;
  #abort: AbortController | null = null;

  constructor() {
    // A chosen paper that gets a job, here or on another page, leaves the selection. It does not come back when the job is cancelled.
    $effect.root(() => {
      $effect(() => {
        for (const row of this.rows) if (row.chosen && jobOfRow(row)) row.chosen = false;
      });
    });
  }

  async read(text: string): Promise<boolean> {
    if (this.reading || !text.trim()) return false;
    this.reading = true;
    this.error = null;
    try {
      const { entries, ignored } = await api.import(text);
      this.#forget();
      this.looked = null;
      this.lookError = null;
      this.ignored = ignored;
      this.rows = entries.map((entry) => {
        const row: Row = {
          id: this.#next++,
          entry,
          title: entry.title ?? '',
          state: entry.arxiv_id || entry.pdf_url ? 'ready' : 'missing',
          found: false,
          chosen: false,
          problem: null,
        };
        row.chosen = row.state === 'ready' && !jobOfRow(row);
        return row;
      });
      return true;
    } catch (error) {
      if (!(error instanceof ApiError)) throw error;
      this.error = error;
      return false;
    } finally {
      this.reading = false;
    }
  }

  clear(): void {
    this.#forget();
    this.rows = [];
    this.ignored = 0;
    this.text = '';
    this.error = null;
    this.looked = null;
    this.lookError = null;
  }

  missing = $derived(this.rows.filter((row) => row.state === 'missing'));
  chosen = $derived(this.rows.filter((row) => row.chosen && row.state === 'ready' && !jobOfRow(row)));

  /** Asks arXiv for each missing title, one after another: arXiv allows one question in 3 seconds. */
  async look(): Promise<void> {
    if (this.looking) return;
    const todo = this.missing.filter((row) => row.title.trim());
    if (!todo.length) return;
    const abort = new AbortController();
    this.#abort = abort;
    this.lookError = null;
    this.looked = null;
    let done = 0;
    let found = 0;
    this.looking = { done, total: todo.length, found };
    for (const row of todo) {
      if (abort.signal.aborted) break;
      row.state = 'looking';
      try {
        const paper = await this.#match(row, abort.signal);
        if (abort.signal.aborted) {
          row.state = 'missing';
          break;
        }
        if (paper) {
          row.entry = {
            ...row.entry,
            arxiv_id: `${paper.arxiv_id}${paper.version ? `v${paper.version}` : ''}`,
            title: paper.title,
            authors: paper.authors,
            year: paper.year,
          };
          row.title = paper.title;
          row.state = 'ready';
          row.found = true;
          row.chosen = !jobOfRow(row);
          found += 1;
        } else row.state = 'none';
      } catch (error) {
        row.state = 'missing';
        if (abort.signal.aborted) break;
        if (!(error instanceof ApiError)) throw error;
        if (error.code !== 'invalid_request') {
          this.lookError = error;
          break;
        }
        // The server cannot search for this title: it is too long, or it has no word. The next ones can still work.
        row.state = 'none';
      }
      done += 1;
      this.looking = { done, total: todo.length, found };
    }
    if (this.#abort !== abort) return;
    this.#abort = null;
    this.looking = null;
    this.looked = { total: done, found, stopped: done < todo.length };
  }

  async #match(row: Row, signal: AbortSignal) {
    // "Vaswani, Ashish" or "Ashish Vaswani": the last name helps when two papers have one title.
    const first = row.entry.authors[0]?.trim() ?? '';
    const last = first.includes(',') ? first.split(',')[0]!.trim() : (first.split(/\s+/).at(-1) ?? '');
    const ask = () => api.match(row.title.trim(), last || null, signal).then((answer) => answer.paper);
    try {
      return await ask();
    } catch (error) {
      // arXiv asks for a pause: wait once, as it says, and go on.
      if (!(error instanceof ApiError) || error.code !== 'source_rate_limited' || (error.retryAfter ?? 30) > 60) throw error;
      await sleep((error.retryAfter ?? 30) * 1000, signal);
      return ask();
    }
  }

  /** Ends the search. What it found stays, and the page says how far it came. */
  stop(): void {
    this.#abort?.abort();
  }

  /** The list of this search goes away, so it must not write its result any more. */
  #forget(): void {
    this.stop();
    this.#abort = null;
    this.looking = null;
  }

  async download(): Promise<void> {
    if (this.sending) return;
    const rows = this.chosen.filter((row) => row.entry.arxiv_id || row.title.trim());
    if (!rows.length) return;
    const items = rows.map(({ entry, title }): NewItem =>
      entry.arxiv_id
        ? { source: 'arxiv', id: entry.arxiv_id }
        : { source: 'web', pdf_url: entry.pdf_url!, title: title.trim(), authors: entry.authors, year: entry.year, doi: entry.doi, page_url: entry.page_url },
    );
    this.sending = { done: 0, total: items.length };
    const result = await createAll(items, (done) => (this.sending = { done, total: items.length }));
    const skipped = new Map(result.skipped.map((one) => [one.index, one]));
    rows.slice(0, result.sent).forEach((row, i) => {
      const skip = skipped.get(i);
      row.chosen = false;
      if (!skip || skip.code === 'duplicate_job') row.state = 'added';
      else {
        row.state = 'refused';
        row.problem = skip.code;
      }
    });
    this.sending = null;
    tell(result);
  }
}

export const importer = new Importer();
