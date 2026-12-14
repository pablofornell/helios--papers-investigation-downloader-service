import { tick } from 'svelte';
import { ApiError } from './api/client';
import type { Job } from './api/types';
import { copyText } from './clipboard';
import { bytes } from './format';
import { bibtexFor, saveText } from './save-file';
import { confirm } from './state/confirm.svelte';
import { live } from './state/live.svelte';
import { session } from './state/session.svelte';
import { toasts } from './state/toasts.svelte';
import { explain, S } from './strings';
import { tex } from './tex';

export function showError(error: unknown): void {
  if (!(error instanceof ApiError)) throw error;
  if (error.code === 'unauthorized') return; // The login screen explains it.
  toasts.show({ kind: 'error', ...explain(error.code) });
}

/** The button that had the focus left with its row. Give keyboard users a place to go on. */
async function keepFocus(): Promise<void> {
  await tick();
  if (document.activeElement && document.activeElement !== document.body) return;
  document.querySelector<HTMLElement>('main h1')?.focus({ preventScroll: true });
}

export async function signOut(): Promise<void> {
  try {
    await session.logout();
  } catch (error) {
    showError(error);
  }
}

/** A paper is small, so a waiting one is cancelled without a question. Retry brings it back. */
export async function cancelJob(job: Job): Promise<void> {
  if (await live.act(job, 'cancel')) toasts.announce(S.downloads.cancelled(tex(job.paper.title)));
  await keepFocus();
}

export async function cancelAll(jobs: Job[]): Promise<void> {
  const ok = await confirm.ask({
    title: S.downloads.cancelAllTitle(jobs.length),
    paragraphs: [S.downloads.cancelAllText],
    confirmLabel: S.downloads.cancelAllConfirm,
    cancelLabel: S.downloads.cancelAllKeep,
    danger: true,
  });
  if (!ok) return;
  // From the end, so that the queue does not start one that is about to be cancelled.
  const done = await live.each([...jobs].reverse(), 'cancel');
  if (done) toasts.show({ kind: 'ok', title: S.downloads.cancelledMany(done) });
  await keepFocus();
}

export async function retryAll(jobs: Job[]): Promise<void> {
  const done = await live.each([...jobs].reverse(), 'retry');
  if (done) toasts.announce(S.downloads.retriedMany(done));
  await keepFocus();
}

/** Failed and cancelled entries hold no files, so clearing them loses nothing. */
export async function clearJobs(jobs: Job[]): Promise<void> {
  const done = await live.each(jobs, 'remove');
  if (done) toasts.show({ kind: 'ok', title: S.downloads.cleared(done) });
  await keepFocus();
}

export async function removeFromLibrary(jobs: Job[]): Promise<boolean> {
  const one = jobs.length === 1 ? jobs[0]! : null;
  const ok = await confirm.ask({
    title: one ? S.library.removeTitle : S.library.removeManyTitle(jobs.length),
    paragraphs: [...(one ? [tex(one.paper.title)] : []), S.library.removeText],
    code: one?.path ?? undefined,
    confirmLabel: S.library.removeConfirm,
  });
  if (!ok) return false;
  const done = await live.each(jobs, 'remove');
  if (done) toasts.show({ kind: 'ok', title: S.library.removed(done) });
  await keepFocus();
  return done === jobs.length;
}

export async function exportBibtex(jobs: Job[]): Promise<void> {
  try {
    const ids = new Set(jobs.map((job) => job.id));
    const whole = ids.size === live.done.length && live.done.every((job) => ids.has(job.id));
    // Oldest first, as the server writes them.
    const text = await bibtexFor(whole ? 'all' : live.jobs.filter((job) => ids.has(job.id)).map((job) => job.id).reverse());
    saveText(jobs.length === 1 ? 'paper.bib' : 'papers.bib', text);
    toasts.show({ kind: 'ok', title: S.library.exported(jobs.length), text: bytes(new Blob([text]).size) });
  } catch (error) {
    showError(error);
  }
}

export async function copyBibtex(jobs: Job[]): Promise<boolean> {
  try {
    return await copyText(await bibtexFor(jobs.map((job) => job.id)));
  } catch (error) {
    showError(error);
    return false;
  }
}
