import { api, ApiError } from '../api/client';
import type { Job, NewItem, Paper, Skipped } from '../api/types';
import { explain, S } from '../strings';
import { live } from './live.svelte';
import { href } from './router.svelte';
import { toasts } from './toasts.svelte';

const BATCH = 100;

export interface Added {
  created: Job[];
  /** `index` counts in the whole list, not in its batch. */
  skipped: Skipped[];
  /** The batch that failed and what was not sent after it. */
  error: ApiError | null;
  sent: number;
}

export const itemOf = (paper: Paper): NewItem =>
  paper.source === 'arxiv' && paper.arxiv_id
    ? { source: 'arxiv', id: paper.version ? `${paper.arxiv_id}v${paper.version}` : paper.arxiv_id }
    : {
        source: 'web',
        pdf_url: paper.pdf_url,
        title: paper.title,
        authors: paper.authors,
        year: paper.year,
        doi: paper.doi,
        page_url: paper.page_url,
      };

/** Asks for downloads, at most 100 in one request. */
export async function createAll(items: NewItem[], onprogress?: (sent: number) => void): Promise<Added> {
  const result: Added = { created: [], skipped: [], error: null, sent: 0 };
  while (result.sent < items.length) {
    const batch = items.slice(result.sent, result.sent + BATCH);
    try {
      const { created, skipped } = await api.createJobs(batch);
      result.created.push(...created);
      result.skipped.push(...skipped.map((one) => ({ ...one, index: one.index + result.sent })));
      live.add(created);
    } catch (error) {
      if (!(error instanceof ApiError)) throw error;
      result.error = error;
      return result;
    }
    result.sent += batch.length;
    onprogress?.(result.sent);
  }
  return result;
}

/** Says what happened. A problem never hides that some papers were added. */
export function tell({ created, skipped, error }: Added): void {
  const queue = { label: S.add.toDownloads, href: href.downloads() };
  if (error) {
    if (error.code === 'unauthorized') return;
    const setUp = error.code === 'not_initialized';
    toasts.show({
      kind: 'error',
      ...explain(error.code),
      ...(setUp ? { action: { label: S.add.setUp, href: href.settings() } } : {}),
    });
    if (!created.length) return;
  }
  const twice = skipped.filter((one) => one.code === 'duplicate_job').length;
  const refused = skipped.length - twice;
  const notes = [twice ? S.add.twice(twice) : '', refused ? S.add.refused(refused) : ''].filter(Boolean).join(' ');
  if (created.length) toasts.show({ kind: 'ok', title: S.add.added(created.length), text: notes || undefined, action: queue });
  else if (refused) {
    const only = skipped.length === 1 ? skipped[0]! : null;
    toasts.show({ kind: 'error', ...(only ? explain(only.code) : { title: S.add.noneAdded, text: notes }) });
  } else if (twice) toasts.show({ kind: 'info', title: S.add.allTwice(twice), action: queue });
}

class Adder {
  /** Keys of papers on their way to the server. */
  pending = $state.raw<ReadonlySet<string>>(new Set());

  /** `key` is any name for the paper that the button knows. */
  async add(entries: { key: string; item: NewItem }[]): Promise<Added | null> {
    const fresh = entries.filter(({ key }) => !this.pending.has(key));
    if (!fresh.length) return null;
    const keys = new Set(fresh.map(({ key }) => key));
    this.pending = new Set([...this.pending, ...keys]);
    try {
      const result = await createAll(fresh.map(({ item }) => item));
      tell(result);
      return result;
    } finally {
      this.pending = new Set([...this.pending].filter((key) => !keys.has(key)));
    }
  }
}

export const adder = new Adder();
