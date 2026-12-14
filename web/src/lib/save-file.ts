import { api } from './api/client';
import { joinBibtex } from './bibtex';

/** Gives the browser a text as a file. */
export function saveText(name: string, text: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: 'application/x-bibtex;charset=utf-8' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

/** An address has a limit, so many ids go in several requests. */
const IDS = 100;

/** `all` is every finished paper: one answer of the server, whatever the size of the library. */
export async function bibtexFor(jobs: string[] | 'all'): Promise<string> {
  if (jobs === 'all') return api.bibtex();
  const parts: string[] = [];
  for (let i = 0; i < jobs.length; i += IDS) parts.push(await api.bibtex(jobs.slice(i, i + IDS)));
  return joinBibtex(parts);
}
