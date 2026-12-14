// Invented papers. Some have what real ones have: TeX, long titles, many authors, old ids.
import type { Job, Paper, ScholarItem } from '../lib/api/types';

export const ago = (minutes: number): string => new Date(Date.now() - minutes * 60_000).toISOString();

type Seed = [id: string, version: number, date: string, categories: string, title: string, authors: string, abstract: string, extra?: Partial<Paper>];

const A = {
  ml: 'We study how long sequences lose information when a model reads them in one direction only. A small change of the order in which the memory is written removes most of the loss. On five public benchmarks the error falls by 18 to 31 percent with the same number of parameters, and the training time grows by less than 4 percent. We also give a short proof that the bound is tight for sequences of length $n \\geq 2^{k}$, and we show where the method does not help: very short inputs, and inputs without any repeated structure.',
  astro: 'We present spectra of 41 quiet dwarf stars between 3800 and 9100 \\AA{} with a resolving power of $R \\sim 120{,}000$. The depth of the H$\\alpha$ line follows the rotation period with a scatter of only 0.03 dex, which is three times less than in earlier samples. We use this relation to find $T_{\\mathrm{eff}}$ for stars that have no reliable parallax, and we discuss what it means for the search for planets around them.',
  math: 'Let $G$ be a finitely generated group that acts properly on a $\\mathrm{CAT}(0)$ cube complex $X$. We prove that the number of orbits of hyperplanes is bounded by a function of the rank of $G$ alone, if every hyperplane stabilizer is $\\mathbb{Z}^n$ with $n \\leq 2$. The proof uses a new kind of folding sequence. As a corollary, the isomorphism problem is decidable in this class.',
  quant: 'Surface codes need many physical qubits for one logical qubit. We show that a layout with two kinds of ancilla reduces this number by a factor of 1.7 at a physical error rate of $p = 10^{-3}$, without changing the threshold. The decoder runs in $\\mathcal{O}(n \\log n)$ time, and we test it on records of a device with 72 qubits.',
  bio: 'Cells of the same type do not answer in the same way to the same signal. We follow 12,400 single cells over three days and find that one slow protein explains 64 percent of the differences. The result suggests a simple control experiment that can be done with a standard microscope.',
};

const SEEDS: Seed[] = [
  ['2611.04127', 2, '2026-11-06', 'cs.LG cs.CL stat.ML', 'Reading Backwards: Memory Order in Long Sequence Models', 'Mira Halloran, Teun de Wit, Ngozi Adeyemi, Lars Bergström', A.ml, { comment: '14 pages, 6 figures. Code: https://example.org/backwards' }],
  ['2611.01893', 1, '2026-11-03', 'astro-ph.SR astro-ph.EP', 'The H$\\alpha$ Line of Quiet Dwarf Stars as a Clock and a Thermometer', 'Inés Carrasco, Jun Watanabe, Oluwaseun Bello, Petra Novotná, Samuel Reyes, Hanna Lindqvist, Dmitri Volkov, Aiko Mori, Clara Weiss', A.astro, { journal_ref: 'Astron. J. 172, 118 (2026)', doi: '10.1000/example.2026.118' }],
  ['2610.22410', 3, '2026-10-28', 'math.GR math.GT', 'Hyperplanes in $\\mathrm{CAT}(0)$ Cube Complexes with $\\mathbb{Z}^n$ Stabilizers', 'Ilse van Dam, Rafael Quintero', A.math, { comment: '38 pages; v3 corrects Lemma 4.2' }],
  ['2610.18872', 1, '2026-10-22', 'quant-ph cs.ET', 'Fewer Qubits for the Same Surface Code', 'Tomasz Zieliński, Priya Raman, Eun-ji Seo', A.quant],
  ['2610.09315', 1, '2026-10-12', 'q-bio.CB q-bio.QM physics.bio-ph', 'One Slow Protein Explains Most Differences Between Single Cells', 'Femi Okonkwo, Greta Holm, Antoine Lefèvre, Yuki Tanaka', A.bio],
  ['2609.17736', 4, '2026-09-25', 'cond-mat.supr-con cond-mat.str-el', 'Two Gaps and One $T_c$: Strain in Layered Nickelates', 'Lea Brandt, Arjun Mehta, Sofia Ricci', A.quant],
  ['2609.10244', 1, '2026-09-15', 'hep-th gr-qc math-ph', 'Entropy Without Horizons in $\\mathrm{AdS}_3 \\times S^3$', 'Noor Haddad, Viktor Sokolov', A.math],
  ['2608.21005', 2, '2026-08-27', 'cs.CV cs.RO eess.IV', 'Seeing in Fog: Depth from Scattered Light without a Laser', 'Mateo Fuentes, Ingrid Solberg, Kwame Mensah', A.ml],
  ['2607.15520', 1, '2026-07-21', 'stat.ME econ.EM', 'Honest Intervals for Policies that Nobody Followed', 'Beatriz Amaral, Josef Kratochvíl', A.ml],
  ['2606.08811', 1, '2026-06-13', 'physics.flu-dyn nlin.CD', 'Why Coffee Stops Turning Before Tea', 'Elif Yıldız, Henrik Dahl', A.bio],
  ['2605.11902', 2, '2026-05-18', 'hep-ex physics.ins-det', 'Search for Rare Decays $B^0_s \\to \\mu^+\\mu^-\\gamma$ with the Full Data Set of the Northern Collider and an Account of All Sources of Background', Array.from({ length: 2874 }, (_, i) => (i === 0 ? 'G. Aakre' : `${'ABCDEFGHJKLMNPRSTVW'[i % 19]}. Author${i}`)).join(', '), A.quant],
  ['2604.02087', 1, '2026-04-04', 'q-fin.TR cs.GT', 'Small Orders Know More', 'Wei Zhang, Amelia Hart', A.ml],
  ['1706.03762', 7, '2017-06-12', 'cs.CL cs.LG', 'Attention Is All You Need', 'Ashish Vaswani, Noam Shazeer, Niki Parmar, Jakob Uszkoreit, Llion Jones, Aidan N. Gomez, Lukasz Kaiser, Illia Polosukhin', 'The dominant sequence transduction models are based on complex recurrent or convolutional neural networks in an encoder-decoder configuration. The best performing models also connect the encoder and decoder through an attention mechanism. We propose a new simple network architecture, the Transformer, based solely on attention mechanisms, dispensing with recurrence and convolutions entirely.', { updated: '2023-08-02T00:41:18Z', comment: '15 pages, 5 figures' }],
  ['cond-mat/0011267', 1, '2000-11-15', 'cond-mat.stat-mech nlin.AO', 'Sandpiles on Trees', 'Anders Lund, Maria Keller', A.math, { journal_ref: 'J. Stat. Examples 12 (2001) 45-61' }],
];

export function paperOf([id, version, date, categories, title, authors, abstract, extra]: Seed): Paper {
  const list = categories.split(' ');
  return {
    key: `arxiv:${id}v${version}`,
    source: 'arxiv',
    arxiv_id: id,
    version,
    title,
    authors: authors.split(', '),
    abstract,
    published: `${date}T09:30:00Z`,
    updated: version > 1 ? `${date.slice(0, 8)}28T12:00:00Z` : `${date}T09:30:00Z`,
    year: Number(date.slice(0, 4)),
    primary_category: list[0]!,
    categories: list,
    doi: null,
    journal_ref: null,
    comment: null,
    page_url: `https://arxiv.org/abs/${id}v${version}`,
    pdf_url: `https://arxiv.org/pdf/${id}v${version}`,
    ...extra,
  };
}

export const papers: Paper[] = SEEDS.map(paperOf);

export const web: Paper = {
  key: 'web:5f0c9b1e22a47d10',
  source: 'web',
  arxiv_id: null,
  version: null,
  title: 'A Field Guide to Absorption Lines for People Who Build Spectrographs',
  authors: ['Ruth Okafor', 'Pieter Maas'],
  abstract: null,
  published: null,
  updated: null,
  year: 2019,
  primary_category: null,
  categories: [],
  doi: '10.1000/example.2019.7',
  journal_ref: null,
  comment: null,
  page_url: 'https://journals.example.org/guide/7',
  pdf_url: 'https://journals.example.org/guide/7/full.pdf',
};

/* Many papers for long lists. Always the same ones. */
let seed = 7;
const next = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
const pick = <T>(list: readonly T[]): T => list[Math.floor(next() * list.length)]!;
const AREA: [string, number][] = [
  ['cs.LG', 30], ['cs.CV', 12], ['cs.CL', 14], ['stat.ML', 10], ['math.PR', 7], ['math.NT', 4], ['astro-ph.GA', 9], ['astro-ph.CO', 6], ['cond-mat.mtrl-sci', 8],
  ['quant-ph', 11], ['hep-th', 6], ['hep-ph', 4], ['gr-qc', 4], ['physics.optics', 6], ['q-bio.NC', 5], ['eess.SP', 5], ['econ.TH', 2], ['q-fin.RM', 2], ['nlin.CD', 2], ['math-ph', 2], ['nucl-th', 1],
];
const BAG = AREA.flatMap(([id, n]) => Array.from({ length: n }, () => id));
const HOW = ['Fast', 'Robust', 'Exact', 'Sparse', 'A Simple Theory of', 'Limits of', 'On the Stability of', 'Learning', 'Measuring', 'A Survey of', 'Universal', 'Local'];
const WHAT = ['Random Graphs', 'Gradient Flows', 'Galaxy Halos', 'Spin Glasses', 'Kernel Methods', 'Photonic Crystals', 'Neural Operators', 'Prime Gaps', 'Optimal Transport', 'Markov Chains', 'Quantum Channels', 'Dark Matter Halos', 'Language Models', 'Auctions', 'Phase Transitions'];
const WHERE = ['in High Dimensions', 'with Few Samples', 'at Finite Temperature', 'under Noise', 'on $\\mathbb{Z}^d$', 'with Missing Data', 'beyond the Linear Regime', 'for Small Devices', 'near Criticality', 'from Public Data'];
const FIRST = ['Ana', 'Bo', 'Chidi', 'Daria', 'Emil', 'Fatima', 'Goran', 'Hye', 'Ivan', 'Jana', 'Kofi', 'Lena'];
const LAST = ['Alvarez', 'Bianchi', 'Chen', 'Dubois', 'Erdős', 'Fischer', 'Gupta', 'Hansen', 'Ivanova', 'Jensen', 'Kim', 'Lopez', 'Müller', 'Nakamura', 'Olsen', 'Petrov'];

export function manyPapers(count: number): Paper[] {
  seed = 7;
  return Array.from({ length: count }, (_, i) => {
    const year = Math.min(2026, Math.max(1994, Math.round(2026 - next() ** 2.2 * 32)));
    const month = String(1 + Math.floor(next() * (year === 2026 ? 11 : 12))).padStart(2, '0');
    const main = pick(BAG);
    const second = next() > 0.55 ? ` ${pick(BAG)}` : '';
    return paperOf([
      year >= 2015 ? `${String(year).slice(2)}${month}.${String(i + 1).padStart(5, '0')}` : `${String(year).slice(2)}${month}.${String((i % 9999) + 1).padStart(4, '0')}`,
      1 + Math.floor(next() * 3),
      `${year}-${month}-${String(1 + Math.floor(next() * 27)).padStart(2, '0')}`,
      main + (second.trim() === main ? '' : second),
      `${pick(HOW)} ${pick(WHAT)} ${pick(WHERE)}`,
      Array.from({ length: 1 + Math.floor(next() * 6) }, () => `${pick(FIRST)} ${pick(LAST)}`).join(', '),
      A.ml,
    ]);
  });
}

let nextId = 1;
export function makeJob(paper: Paper, patch: Partial<Job> & { progress?: number } = {}): Job {
  const { progress = patch.state === 'done' ? 1 : 0, ...rest } = patch;
  const total = rest.total_bytes ?? 600_000 + ((paper.title.length * 7919) % 5000) * 1400;
  const id = `0000${nextId++}`.slice(-5);
  const done = rest.state === 'done';
  return {
    id: `job-${id}`,
    paper: { ...paper, abstract: null },
    state: 'queued',
    wait_reason: null,
    error: null,
    total_bytes: progress ? total : null,
    done_bytes: Math.round(total * progress),
    speed_bps: 0,
    attempts: progress ? 1 : 0,
    path: done ? `/mnt/papers/${paper.year ?? 'undated'}/${paper.authors[0]?.split(' ').at(-1) ?? 'Unknown'} ${paper.year ?? ''} - ${paper.title.replace(/[\\$^{}/:]/g, '')} [${paper.arxiv_id ? `${paper.arxiv_id.replace('/', '_')}v${paper.version}` : paper.key.slice(4)}].pdf` : null,
    sha256: done ? 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855' : null,
    verified: done ? (paper.source === 'arxiv' ? 'size' : 'format') : null,
    created_at: ago(60),
    started_at: null,
    finished_at: null,
    ...rest,
  };
}

export const scholarItems: ScholarItem[] = [
  { title: 'Attention is all you need', authors: ['A Vaswani', 'N Shazeer', 'N Parmar'], summary: 'A Vaswani, N Shazeer, N Parmar… - Advances in neural …, 2017 - proceedings.neurips.cc', snippet: 'The dominant sequence transduction models are based on complex recurrent or convolutional neural networks in an encoder and decoder configuration…', year: 2017, cited_by: 148_210, cited_by_url: 'https://scholar.google.com/scholar?cites=1', page_url: 'https://proceedings.neurips.cc/paper/7181', pdf_url: 'https://proceedings.neurips.cc/paper/7181.pdf', arxiv_id: '1706.03762' },
  { title: 'Spectral signatures in the classroom: a cheap spectrograph', authors: ['R Okafor', 'P Maas'], summary: 'R Okafor, P Maas - Journal of Example Physics, 2021 - example.org', snippet: 'We describe an instrument made of paper and one grating. Students measured the sodium lines with an error of 2 nm…', year: 2021, cited_by: 37, cited_by_url: 'https://scholar.google.com/scholar?cites=2', page_url: 'https://physics.example.org/a/21', pdf_url: 'https://physics.example.org/a/21.pdf', arxiv_id: null },
  { title: 'Fewer qubits for the same surface code', authors: ['T Zieliński', 'P Raman'], summary: 'T Zieliński, P Raman, E Seo - 2026 - publisher.example.com', snippet: 'Surface codes need many physical qubits for one logical qubit. We show that a layout with two kinds of ancilla…', year: 2026, cited_by: 4, cited_by_url: null, page_url: 'https://publisher.example.com/qubits', pdf_url: null, arxiv_id: null },
  { title: 'On the history of the solar spectrum', authors: ['M Keller'], summary: 'M Keller - 1998 - books.example.com', snippet: 'From the first dark lines to the atlas of Rowland…', year: 1998, cited_by: 212, cited_by_url: 'https://scholar.google.com/scholar?cites=4', page_url: 'https://books.example.com/solar', pdf_url: null, arxiv_id: null },
];
