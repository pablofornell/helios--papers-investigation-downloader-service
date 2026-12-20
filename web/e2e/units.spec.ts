import { readFile } from 'node:fs/promises';
import { expect, test } from '@playwright/test';
import type { Paper } from '../src/lib/api/types';
import { bibtexOf, joinBibtex } from '../src/lib/bibtex';
import { arxivId, parseInput, safeUrl, withoutFragment } from '../src/lib/paperref';
import { signatureOf, stableKey } from '../src/lib/signature';
import { tex } from '../src/lib/tex';
import { papers } from '../src/mock/data';

test('TeX becomes readable text, and the rest stays as it is', () => {
  const cases: [string, string][] = [
    ['$\\mathcal{O}(n \\log n)$ time', '𝒪(n log n) time'],
    ['Zeros of $L$-functions over $\\mathbb{Q}$', 'Zeros of L-functions over ℚ'],
    ['H$_2$O and x$^{10}$', 'H₂O and x¹⁰'],
    ['\\emph{Very} \\textbf{bold}', 'Very bold'],
    ["Erd\\H{o}s and G\\\"odel, Poincar\\'e", 'Erdős and Gödel, Poincaré'],
    ['$B^0_s \\to \\mu^+\\mu^-$', 'B⁰ₛ → μ⁺μ⁻'],
    ['It costs $5 and $7', 'It costs $5 and $7'],
    ['100\\% of a \\& b', '100% of a & b'],
    ['<b>not html</b>', '<b>not html</b>'],
    ['Plain title', 'Plain title'],
  ];
  for (const [source, wanted] of cases) expect(tex(source), source).toBe(wanted);
  // Nothing breaks on broken text.
  for (const source of ['$', '\\', '{', '}', '$\\frac{1}{', '^', '$x^$', '\\begin{array}']) expect(typeof tex(source)).toBe('string');
});

test('what people paste', () => {
  const arxiv = (text: string) => {
    const found = parseInput(text);
    return found.kind === 'arxiv' ? found.ref : found.kind;
  };
  expect(arxiv('1706.03762')).toBe('1706.03762');
  expect(arxiv(' arXiv:1706.03762v7 ')).toBe('1706.03762v7');
  expect(arxiv('https://arxiv.org/abs/cond-mat/0011267v1')).toBe('cond-mat/0011267v1');
  expect(arxiv('https://arxiv.org/pdf/1706.03762v7.pdf#page=3')).toBe('1706.03762v7');
  expect(arxiv('arxiv.org/abs/2005.14165')).toBe('2005.14165');
  expect(arxiv('https://doi.org/10.48550/arXiv.1706.03762')).toBe('1706.03762');
  expect(arxiv('1799.03762')).toBe('text');
  expect(arxiv('attention is all')).toBe('text');
  expect(parseInput('https://a.example/x.pdf?download=1')).toMatchObject({ kind: 'pdf', host: 'a.example' });
  expect(arxivId('nothing/0011267')).toBeNull();
  for (const bad of ['javascript:alert(1)', 'data:text/html,x', 'file:///etc/passwd', 'https://user:pw@example.org/', '//example.org/a']) expect(safeUrl(bad), bad).toBeNull();
});

test('a notch signature is always the same for one paper, in all its versions', () => {
  const paper = papers[0]!;
  expect(signatureOf(paper)).toEqual(signatureOf({ ...paper }));
  // A known card edge: a change of the hash would change every card in every library.
  expect(paper.key).toBe('arxiv:2611.04127v2');
  expect(signatureOf(paper).notches.map(Number).join('')).toBe('0011010000010111');
  // Other categories give another cache entry, so this is computed again, and the edge is the same.
  expect(signatureOf({ ...paper, key: 'arxiv:2611.04127v1', categories: ['math.GT'] }).notches).toEqual(signatureOf(paper).notches);
  expect(signatureOf({ ...paper, key: paper.key.replace(/v\d+$/, 'v9') }).notches).toEqual(signatureOf(paper).notches);
  expect(signatureOf(papers[1]!).notches).not.toEqual(signatureOf(paper).notches);
  for (const one of papers) {
    const count = signatureOf(one).notches.filter(Boolean).length;
    expect(count).toBeGreaterThanOrEqual(4);
    expect(count).toBeLessThanOrEqual(7);
  }
  expect(signatureOf(paper).tabs.map((one) => one.category)).toEqual(['cs.LG', 'cs.CL', 'stat.ML']);
  expect(stableKey('web:5f0c9b1e22a47d10')).toBe('web:5f0c9b1e22a47d10');
});

// Made by the code of the server, not by hand: accents, groups, broken TeX, names with small words, no title, no author.
const fromServer = async () => JSON.parse(await readFile('e2e/bibtex.server.json', 'utf8')) as { papers: Paper[]; alone: string[]; twice: string };

test('BibTeX has the same key and the same escapes as on the server', async () => {
  const server = await fromServer();
  expect(server.papers.length).toBeGreaterThan(15);
  server.papers.forEach((paper, i) => expect(bibtexOf(paper), paper.title).toBe(server.alone[i]));
});

test('several answers of the server become one text with keys as in one answer', async () => {
  const server = await fromServer();
  expect(joinBibtex([...server.alone, ...server.alone])).toBe(server.twice);
  // A part can have its own second key already.
  const [one, two] = [server.alone[0]!, server.alone[0]!.replace('carrasco2026h,', 'carrasco2026h-2,')];
  const keys = [...joinBibtex([`${one}\n${two}`, `${one}\n${two}`]).matchAll(/^@misc\{(.+),$/gm)].map((match) => match[1]);
  expect(keys).toEqual(['carrasco2026h', 'carrasco2026h-2', 'carrasco2026h-3', 'carrasco2026h-4']);
});

test('a link without its fragment', () => {
  expect(withoutFragment('https://a.example/x.pdf?y=1#page=3')).toBe('https://a.example/x.pdf?y=1');
  expect(withoutFragment('https://a.example/x.pdf#')).toBe('https://a.example/x.pdf');
  expect(withoutFragment('https://a.example/x.pdf')).toBe('https://a.example/x.pdf');
});
