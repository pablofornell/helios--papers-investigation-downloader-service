// The spectral signature: the cover that papers do not have. It is drawn from the key and the categories of a
// paper, so the same paper always has the same lines. The version is left out: v1 and v7 are one paper.
import type { Paper } from './api/types';
import { fieldOf } from './arxiv';

export interface Line {
  /** 0 to 1 along the strip. */
  at: number;
  /** In pixels, so that the lines stay thin on a wide strip. */
  width: number;
  /** 0 to 1. */
  strength: number;
  hue: number | null;
}

/** One part of the strip for each category. The main category is first and has the most room. */
export interface Segment {
  category: string | null;
  from: number;
  to: number;
  hue: number | null;
}

export interface Signature {
  segments: Segment[];
  lines: Line[];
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

/** Two subjects of one field are near each other, not the same. */
function hueOf(category: string): number | null {
  const field = fieldOf(category);
  return field ? field.hue + (category.includes('.') ? (hash(category) % 13) - 6 : 0) : null;
}

const MAX_SEGMENTS = 5;

export const stableKey = (key: string): string => key.replace(/^(arxiv:.+?)v\d+$/, '$1');

export function signatureOf(paper: Source): Signature {
  const main = paper.primary_category ?? paper.categories[0] ?? null;
  const all = main ? [main, ...paper.categories.filter((one) => one !== main)].slice(0, MAX_SEGMENTS) : [];
  const total = 2 + all.length;
  let from = 0;
  const segments: Segment[] = all.map((category, i) => {
    const to = i === all.length - 1 ? 1 : from + (i === 0 ? 3 : 1) / total;
    const segment = { category, from, to, hue: hueOf(category) };
    from = to;
    return segment;
  });
  if (!segments.length) segments.push({ category: null, from: 0, to: 1, hue: null });

  const next = random(hash(stableKey(paper.key)));
  const count = 9 + Math.floor(next() * 6);
  const lines: Line[] = [];
  for (let i = 0; i < count; i += 1) {
    // One line in each slot, at a free place in it: never even, never in a heap.
    const at = (i + 0.12 + next() * 0.76) / count;
    const strength = 0.3 + next() ** 1.6 * 0.7;
    const segment = segments.find((one) => at < one.to) ?? segments.at(-1)!;
    lines.push({ at, width: strength > 0.75 ? 3 : strength > 0.45 ? 2 : 1, strength, hue: segment.hue });
  }
  return { segments, lines };
}

const color = (token: string, hue: number | null, alpha = 1): string => {
  const base = hue == null ? `var(--${token}-none)` : `oklch(var(--${token}) ${hue.toFixed(0)})`;
  return alpha >= 1 ? base : `color-mix(in oklab, ${base} ${Math.round(alpha * 100)}%, transparent)`;
};

const CACHE = new Map<string, string>();

/**
 * The strip as a CSS background. The tokens `--sig-band` and `--sig-line` make it a dark-line spectrum
 * (absorption) in the light theme and a bright-line spectrum (emission) in the dark theme.
 */
export function signatureBackground(paper: Source, direction: 'right' | 'bottom'): string {
  const key = `${direction} ${paper.key} ${paper.primary_category} ${paper.categories.join(' ')}`;
  const known = CACHE.get(key);
  if (known) return known;
  const { segments, lines } = signatureOf(paper);
  const pct = (value: number) => `${(value * 100).toFixed(2)}%`;
  const strokes: string[] = [];
  for (const { at, width, strength, hue } of lines) {
    const half = width / 2;
    const paint = color('sig-line', hue, strength);
    strokes.push(
      `transparent calc(${pct(at)} - ${half}px)`,
      `${paint} calc(${pct(at)} - ${half}px)`,
      `${paint} calc(${pct(at)} + ${half}px)`,
      `transparent calc(${pct(at)} + ${half}px)`,
    );
  }
  const bands = segments.flatMap(({ from, to, hue }) => {
    const soft = Math.min(0.02, (to - from) / 4);
    return [
      `${color('sig-band', hue == null ? null : hue - 9)} ${pct(from + (from ? soft : 0))}`,
      `${color('sig-band', hue == null ? null : hue + 9)} ${pct(to - (to < 1 ? soft : 0))}`,
    ];
  });
  const css = `linear-gradient(to ${direction}, ${strokes.join(', ')}), linear-gradient(to ${direction}, ${bands.join(', ')})`;
  if (CACHE.size > 6000) CACHE.clear();
  CACHE.set(key, css);
  return css;
}
