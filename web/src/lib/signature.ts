// The notch signature: the cover that papers do not have. Each paper is an index card with a row of holes along one
// edge, and some holes are punched open into notches, as on the edge-notched cards that indexed papers before
// computers. Which holes are notches comes from a hash of the key, so one paper always has one card edge. The
// version is left out: v1 and v7 are one paper.
import type { Paper } from './api/types';
import { fieldOf } from './arxiv';

/** Holes along the edge of a card. */
export const HOLES = 16;

/** A category of the paper, as a colored tab. The main category is first. */
export interface Tab {
  category: string | null;
  hue: number | null;
}

export interface Signature {
  /** One entry for each hole, from the start of the edge: true when the hole is punched into a notch. */
  notches: boolean[];
  tabs: Tab[];
}

type Source = Pick<Paper, 'key' | 'primary_category' | 'categories'>;

function hash(text: string): number {
  let h = 2166136261;
  for (let i = 0; i < text.length; i += 1) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  return h >>> 0;
}

function random(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const MAX_TABS = 5;

export const stableKey = (key: string): string => key.replace(/^(arxiv:.+?)v\d+$/, '$1');

/** The hue of a category: the hue of its field, or null for papers from other sites. */
export const hueOf = (category: string | null): number | null => (category ? (fieldOf(category)?.hue ?? null) : null);

const CACHE = new Map<string, Signature>();

export function signatureOf(paper: Source): Signature {
  const main = paper.primary_category ?? paper.categories[0] ?? null;
  const cacheKey = `${stableKey(paper.key)} ${main} ${paper.categories.join(' ')}`;
  const known = CACHE.get(cacheKey);
  if (known) return known;

  const all = main ? [main, ...paper.categories.filter((one) => one !== main)].slice(0, MAX_TABS) : [];
  const tabs: Tab[] = all.length ? all.map((category) => ({ category, hue: hueOf(category) })) : [{ category: null, hue: null }];

  // Four to seven notches, at free places: a few are enough to tell two cards apart, and the edge stays calm.
  const next = random(hash(stableKey(paper.key)));
  const order = Array.from({ length: HOLES }, (_, i) => i);
  for (let i = HOLES - 1; i > 0; i -= 1) {
    const j = Math.floor(next() * (i + 1));
    [order[i], order[j]] = [order[j]!, order[i]!];
  }
  const count = 4 + Math.floor(next() * 4);
  const notches = Array.from({ length: HOLES }, () => false);
  for (const at of order.slice(0, count)) notches[at] = true;

  const signature = { notches, tabs };
  if (CACHE.size > 6000) CACHE.clear();
  CACHE.set(cacheKey, signature);
  return signature;
}
