// BibTeX by the rules of the server (crates/pids-server/src/sources/bibtex.rs), for a paper that has no job yet.
// So the key that a user copies today is the key of the file after the download.
import type { Paper } from './api/types';

const SMALL = new Set(['a', 'an', 'the', 'on', 'in', 'of', 'for', 'to']);

/** The letters with an accent that the server reads as their base letter. It leaves others out of the key. */
const ACCENTED = new Set('ÀÁÂÃÄÅÇÈÉÊËÌÍÎÏÑÒÓÔÕÖÙÚÛÜÝàáâãäåçèéêëìíîïñòóôõöùúûüýÿĀāĂăĄąĆćĈĉĊċČčĎďĒēĔĕĖėĘęĚěĜĝĞğĠġĢģĤĥĨĩĪīĬĭĮįİĴĵĶķĹĺĻļŃńŅņŇňŌōŎŏŐőŔŕŖŗŘřŚśŜŝŞşŠšŢţŤťŨũŪūŬŭŮůŰűŲųŴŵŶŷŸŹźŻżŽžǍǎǦǧǴǵǸǹṢṣṬṭẠạẸẹỊịỌọỤụ');
const LETTERS = new Map(Object.entries({ ß: 'ss', ø: 'o', Ø: 'o', ł: 'l', Ł: 'l', æ: 'ae', Æ: 'ae', œ: 'oe', Œ: 'oe', đ: 'd', Đ: 'd', ð: 'd', Ð: 'd', þ: 'th', Þ: 'th' }));

/** Only ASCII letters and digits, in lower case. */
const plain = (text: string): string =>
  [...text]
    .map((c) => (/[a-zA-Z0-9]/.test(c) ? c : ACCENTED.has(c) ? c.normalize('NFD')[0]! : (LETTERS.get(c) ?? '')))
    .join('')
    .toLowerCase();

const wordsOf = (text: string): string[] => text.split(/\p{White_Space}+/u).filter(Boolean);

/** The last name in `Ashish Vaswani`, `Vaswani, Ashish`, `Laurens van der Maaten` or `John Smith Jr.` */
function lastName(name: string): string {
  if (name.includes(',')) return name.slice(0, name.indexOf(','));
  const words = wordsOf(name);
  if (/(?:Collaboration|Consortium)$/.test(words.at(-1) ?? '')) return name;
  while (words.length > 1 && /^(?:Jr|Sr|II|III|IV)\.*$/.test(words.at(-1)!)) words.pop();
  let start = words.length - 1;
  // `van der`, `de la`: small words before the last name, but never the first name.
  while (start > 1 && /^[\p{Lowercase}']+$/u.test(words[start - 1]!)) start -= 1;
  return words.slice(Math.max(0, start)).join(' ');
}

function keyOf(paper: Paper): string {
  const word = paper.title
    .split(/[^\p{Alphabetic}\p{N}]+/u)
    .map(plain)
    .find((one) => one && !SMALL.has(one));
  return `${plain(lastName(paper.authors[0] ?? ''))}${paper.year ?? ''}${word ?? ''}` || 'paper';
}

const MARKS: Record<string, string> = {
  '&': '\\&',
  '%': '\\%',
  '#': '\\#',
  _: '\\_',
  '\\': '\\textbackslash{}',
  '{': '\\textbraceleft{}',
  '}': '\\textbraceright{}',
  '~': '\\textasciitilde{}',
  '^': '\\textasciicircum{}',
};

function balanced(text: string): boolean {
  let depth = 0;
  for (const c of text) {
    if (c === '{') depth += 1;
    if (c === '}' && (depth -= 1) < 0) return false;
  }
  return depth === 0 && !text.endsWith('\\');
}

/** LaTeX shows the text as it is. Math (`$x^2$`) stays math, but only when every formula is whole. */
function escape(text: string): string {
  const parts = text.split('$');
  const math = parts.length % 2 === 1 && parts.every((part, i) => i % 2 === 0 || (part !== '' && balanced(part)));
  return parts
    .map((part, i) => (math && i % 2 ? part : part.replace(/[&%#_\\{}~^]/g, (c) => MARKS[c]!)))
    .join(math ? '$' : '\\$');
}

/** Braces keep a name of a group, or with an "and", in one piece. */
function author(name: string): string {
  const lower = name.toLowerCase();
  const whole = /(?:collaboration|consortium|team|group)$/.test(lower) || wordsOf(lower).includes('and');
  return whole ? `{${escape(name)}}` : escape(name);
}

/** Links and DOIs are not escaped, but they must not end the value. */
const raw = (text: string): string => text.replaceAll('{', '%7B').replaceAll('}', '%7D').replaceAll('\\', '%5C');

export function bibtexOf(paper: Paper): string {
  const arxiv = paper.source === 'arxiv';
  const fields: [string, string][] = [
    // The second braces keep the case of the title.
    ['title', `{${escape(paper.title)}}`],
    ['author', paper.authors.map(author).join(' and ')],
    ['year', String(paper.year ?? '')],
    ['eprint', arxiv ? (paper.arxiv_id ?? '') : ''],
    ['archiveprefix', arxiv ? 'arXiv' : ''],
    ['primaryclass', arxiv ? (paper.primary_category ?? '') : ''],
    ['doi', raw(paper.doi ?? '')],
    ['note', escape(paper.journal_ref ?? '')],
    // For a paper from the web the link to the file is the one that can be lost.
    ['url', raw((arxiv && paper.page_url) || paper.pdf_url)],
  ];
  const lines = fields.filter(([, value]) => value).map(([name, value]) => `  ${name} = {${value}},\n`);
  return `@misc{${keyOf(paper)},\n${lines.join('')}}\n`;
}

/**
 * One text from several answers of the server. It makes keys unique only inside one answer (`key`, `key-2`, ...),
 * so this counts again over all of them. A key has no other hyphen.
 */
export function joinBibtex(parts: string[]): string {
  const seen = new Map<string, number>();
  const unique = (_: string, key: string): string => {
    const n = (seen.get(key) ?? 0) + 1;
    seen.set(key, n);
    return `@misc{${key}${n > 1 ? `-${n}` : ''},`;
  };
  return parts
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => `${part.replace(/^@misc\{([a-z0-9]+)(?:-\d+)?,$/gm, unique)}\n`)
    .join('\n');
}
