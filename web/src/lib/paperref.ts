// Reads what people paste: an arXiv id, a link to arXiv, or a direct link to a PDF.
import { isArchive } from './arxiv';

export type Parsed =
  | { kind: 'arxiv'; ref: string }
  | { kind: 'pdf'; url: string; host: string }
  | { kind: 'text' };

const NEW = /^(\d{4}\.\d{4,5})(v[1-9]\d?)?$/i;
const OLD = /^([a-z][a-z-]*[a-z])(?:\.[a-z-]{2,10})?\/(\d{7})(v[1-9]\d?)?$/i;

/** `1706.03762v7` or `cond-mat/0011267`, or null. */
export function arxivId(text: string): string | null {
  const fresh = NEW.exec(text);
  if (fresh) {
    const month = Number(text.slice(2, 4));
    return month >= 1 && month <= 12 ? `${fresh[1]}${(fresh[2] ?? '').toLowerCase()}` : null;
  }
  const old = OLD.exec(text);
  if (!old || !isArchive(old[1]!.toLowerCase())) return null;
  return `${old[1]!.toLowerCase()}/${old[2]}${(old[3] ?? '').toLowerCase()}`;
}

const HOSTS = /^(?:www\.|export\.|browse\.)?arxiv\.org$|^(?:www\.)?(?:alphaxiv\.org|ar5iv\.org)$|^ar5iv\.labs\.arxiv\.org$/i;

/** An http or https address without a hidden user name, or null. */
export function safeUrl(raw: string | null | undefined): string | null {
  const text = raw?.trim() ?? '';
  if (!text || text.length > 4000 || !/^https?:\/\//i.test(text)) return null;
  try {
    const url = new URL(text);
    return (url.protocol === 'https:' || url.protocol === 'http:') && !url.username && !url.password ? url.href : null;
  } catch {
    return null;
  }
}

export const hostOf = (url: string): string => {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return url;
  }
};

export function parseInput(raw: string): Parsed {
  const text = raw.trim().replace(/^<|>$/g, '');
  if (!text || /\s/.test(text)) return { kind: 'text' };
  const bare = arxivId(text.replace(/^arxiv:/i, ''));
  if (bare) return { kind: 'arxiv', ref: bare };
  const address = safeUrl(/^(?:www\.|export\.)?(?:arxiv|alphaxiv)\.org\//i.test(text) ? `https://${text}` : text);
  if (!address) return { kind: 'text' };
  const url = new URL(address);
  let path: string;
  try {
    path = decodeURIComponent(url.pathname);
  } catch {
    path = url.pathname;
  }
  if (HOSTS.test(url.hostname)) {
    const match = /^\/(?:abs|pdf|html|format|ps|src|e-print)\/(.+?)(?:\.pdf)?\/?$/i.exec(path);
    const id = match && arxivId(match[1]!);
    return id ? { kind: 'arxiv', ref: id } : { kind: 'text' };
  }
  if (/^(?:dx\.)?doi\.org$/i.test(url.hostname)) {
    const match = /^\/10\.48550\/arxiv\.(.+?)\/?$/i.exec(path);
    const id = match && arxivId(match[1]!);
    return id ? { kind: 'arxiv', ref: id } : { kind: 'text' };
  }
  if (/\.pdf$/i.test(path) || /\/pdf(?:\/|$)/i.test(path)) return { kind: 'pdf', url: address, host: hostOf(address) };
  return { kind: 'text' };
}

/** The link as the server keeps it for a paper: without `#page=3`. */
export function withoutFragment(url: string): string {
  if (!url.includes('#')) return url;
  try {
    const plain = new URL(url);
    plain.hash = '';
    return plain.href;
  } catch {
    return url;
  }
}

/** The name of a file on the server, for a copy of it on this computer. */
export const fileName = (path: string | null): string => path?.split('/').at(-1) || 'paper.pdf';
