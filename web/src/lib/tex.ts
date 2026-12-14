// Simple TeX from titles and abstracts as readable Unicode text. What this cannot read stays as its source.
// The result is a string for a text node. It is never HTML.

const GREEK: Record<string, string> = {
  alpha: 'α', beta: 'β', gamma: 'γ', delta: 'δ', epsilon: 'ϵ', varepsilon: 'ε', zeta: 'ζ', eta: 'η', theta: 'θ', vartheta: 'ϑ',
  iota: 'ι', kappa: 'κ', varkappa: 'ϰ', lambda: 'λ', mu: 'μ', nu: 'ν', xi: 'ξ', omicron: 'ο', pi: 'π', varpi: 'ϖ', rho: 'ρ', varrho: 'ϱ',
  sigma: 'σ', varsigma: 'ς', tau: 'τ', upsilon: 'υ', phi: 'φ', varphi: 'φ', chi: 'χ', psi: 'ψ', omega: 'ω',
  Gamma: 'Γ', Delta: 'Δ', Theta: 'Θ', Lambda: 'Λ', Xi: 'Ξ', Pi: 'Π', Sigma: 'Σ', Upsilon: 'Υ', Phi: 'Φ', Psi: 'Ψ', Omega: 'Ω',
};

const SYMBOLS: Record<string, string> = {
  times: '×', cdot: '·', cdots: '⋯', ldots: '…', dots: '…', vdots: '⋮', pm: '±', mp: '∓', div: '÷', ast: '∗', star: '⋆', circ: '∘', bullet: '•',
  oplus: '⊕', ominus: '⊖', otimes: '⊗', odot: '⊙', wedge: '∧', land: '∧', vee: '∨', lor: '∨', cap: '∩', cup: '∪', setminus: '∖', backslash: '\\',
  leq: '≤', le: '≤', leqslant: '≤', geq: '≥', ge: '≥', geqslant: '≥', neq: '≠', ne: '≠', ll: '≪', gg: '≫', approx: '≈', sim: '∼', simeq: '≃',
  cong: '≅', equiv: '≡', propto: '∝', lesssim: '≲', gtrsim: '≳', prec: '≺', succ: '≻', preceq: '⪯', succeq: '⪰', doteq: '≐', asymp: '≍',
  in: '∈', notin: '∉', ni: '∋', subset: '⊂', subseteq: '⊆', subsetneq: '⊊', supset: '⊃', supseteq: '⊇', emptyset: '∅', varnothing: '∅',
  forall: '∀', exists: '∃', neg: '¬', lnot: '¬', top: '⊤', bot: '⊥', perp: '⊥', parallel: '∥', mid: '∣', vert: '|', Vert: '‖', vdash: '⊢', models: '⊨',
  to: '→', rightarrow: '→', longrightarrow: '⟶', leftarrow: '←', gets: '←', leftrightarrow: '↔', Rightarrow: '⇒', Longrightarrow: '⟹', implies: '⟹',
  Leftarrow: '⇐', Leftrightarrow: '⇔', iff: '⟺', mapsto: '↦', uparrow: '↑', downarrow: '↓', hookrightarrow: '↪', rightleftharpoons: '⇌',
  partial: '∂', nabla: '∇', infty: '∞', int: '∫', iint: '∬', oint: '∮', sum: '∑', prod: '∏', coprod: '∐', hbar: 'ℏ', hslash: 'ℏ', ell: 'ℓ', Re: 'ℜ', Im: 'ℑ',
  aleph: 'ℵ', wp: '℘', angle: '∠', triangle: '△', square: '□', Box: '□', Diamond: '◇', dagger: '†', ddagger: '‡', prime: '′', degree: '°',
  langle: '⟨', rangle: '⟩', lfloor: '⌊', rfloor: '⌋', lceil: '⌈', rceil: '⌉', lbrace: '{', rbrace: '}', colon: ':', ltimes: '⋉', rtimes: '⋊', bowtie: '⋈',
  sun: '☉', checkmark: '✓', S: '§', P: '¶', pounds: '£', copyright: '©', aa: 'å', AA: 'Å', ae: 'æ', AE: 'Æ', oe: 'œ', OE: 'Œ', o: 'ø', O: 'Ø', ss: 'ß', l: 'ł', L: 'Ł', i: 'ı', j: 'ȷ',
  quad: ' ', qquad: ' ', textasciitilde: '~', textendash: '–', textemdash: '—', textquoteright: '’', textbackslash: '\\', textdegree: '°', textmu: 'μ', euro: '€',
  // Spaces and sizes that change nothing here.
  displaystyle: '', textstyle: '', scriptstyle: '', limits: '', nolimits: '', noindent: '', big: '', Big: '', bigg: '', Bigg: '', bigl: '', bigr: '', Bigl: '', Bigr: '',
  left: '', right: '', it: '', bf: '', em: '', rm: '', tt: '', sc: '', sl: '', sf: '', cal: '', small: '', tiny: '', large: '', xspace: '', protect: '', centering: '', par: ' ', newline: ' ',
};

const FUNCTIONS = new Set(['log', 'ln', 'lg', 'exp', 'sin', 'cos', 'tan', 'cot', 'sec', 'csc', 'sinh', 'cosh', 'tanh', 'arcsin', 'arccos', 'arctan', 'max', 'min', 'sup', 'inf', 'lim', 'limsup', 'liminf', 'det', 'dim', 'ker', 'deg', 'gcd', 'arg', 'hom', 'Pr', 'mod']);

/** Commands that only change how their text looks. */
const WRAPPERS = new Set(['emph', 'textit', 'textbf', 'textrm', 'texttt', 'textsc', 'textsf', 'textsl', 'textnormal', 'text', 'mathrm', 'mathit', 'mathsf', 'mathtt', 'mathnormal', 'mathbf', 'boldsymbol', 'bm', 'pmb', 'operatorname', 'mbox', 'hbox', 'underline', 'uppercase', 'url', 'ensuremath', 'mathop', 'mathscr', 'mathfrak', 'mathcal', 'mathbb', 'mathds', 'footnotesize', 'textsuperscript', 'textsubscript', 'uline', 'xspace']);

const DOUBLE: Record<string, string> = { C: 'ℂ', H: 'ℍ', N: 'ℕ', P: 'ℙ', Q: 'ℚ', R: 'ℝ', Z: 'ℤ', 1: '𝟙' };
const SCRIPT: Record<string, string> = { B: 'ℬ', E: 'ℰ', F: 'ℱ', H: 'ℋ', I: 'ℐ', L: 'ℒ', M: 'ℳ', R: 'ℛ', e: 'ℯ', g: 'ℊ', o: 'ℴ' };
const FRAKTUR: Record<string, string> = { C: 'ℭ', H: 'ℌ', I: 'ℑ', R: 'ℜ', Z: 'ℨ' };

function shift(text: string, special: Record<string, string>, upper: number, lower: number, digit = 0): string {
  return [...text]
    .map((c) => {
      if (special[c]) return special[c];
      const code = c.charCodeAt(0);
      if (c >= 'A' && c <= 'Z') return String.fromCodePoint(upper + code - 65);
      if (c >= 'a' && c <= 'z') return String.fromCodePoint(lower + code - 97);
      if (digit && c >= '0' && c <= '9') return String.fromCodePoint(digit + code - 48);
      return c;
    })
    .join('');
}

const SUP: Record<string, string> = {};
const SUB: Record<string, string> = {};
[...'0123456789+-=()abcdefghijklmnoprstuvwxyz'].forEach((c, i) => (SUP[c] = [...'⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻ'][i]!));
[...'ABDEGHIJKLMNOPRTUVW'].forEach((c, i) => (SUP[c] = [...'ᴬᴮᴰᴱᴳᴴᴵᴶᴷᴸᴹᴺᴼᴾᴿᵀᵁⱽᵂ'][i]!));
[...'0123456789+-=()aehijklmnoprstuvx'].forEach((c, i) => (SUB[c] = [...'₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ'][i]!));
Object.assign(SUP, { '−': '⁻', '′': '′', '∗': '*', '*': '*', '∘': '°', '†': '†', '⊤': '⊤', '⊥': '⊥', β: 'ᵝ', γ: 'ᵞ', δ: 'ᵟ', φ: 'ᵠ', χ: 'ᵡ', ' ': '' });
Object.assign(SUB, { '−': '₋', β: 'ᵦ', γ: 'ᵧ', ρ: 'ᵨ', φ: 'ᵩ', χ: 'ᵪ', ' ': '' });

/** A raised or lowered text. Without Unicode letters for it, the mark stays: `x_max`, `x^(a, b)`. */
function script(text: string, up: boolean): string {
  const plain = text.trim();
  if (!plain) return '';
  const table = up ? SUP : SUB;
  const letters = [...plain];
  if (letters.every((c) => table[c] !== undefined)) return letters.map((c) => table[c]).join('');
  return `${up ? '^' : '_'}${/^[\p{L}\p{N}\p{M}]+$/u.test(plain) || letters.length === 1 ? plain : `(${plain})`}`;
}

const ACCENTS: Record<string, string> = {
  "'": '́', '`': '̀', '^': '̂', '"': '̈', '~': '̃', '=': '̄', '.': '̇',
  u: '̆', v: '̌', H: '̋', c: '̧', k: '̨', r: '̊', d: '̣', b: '̱',
  hat: '̂', widehat: '̂', tilde: '̃', widetilde: '̃', bar: '̄', overline: '̅', vec: '⃗', dot: '̇', ddot: '̈', check: '̌', breve: '̆', acute: '́', grave: '̀', mathring: '̊',
};

function accent(text: string, mark: string): string {
  const letters = [...text.replace('ı', 'i').replace('ȷ', 'j')];
  // A long text under one bar or hat is clearer without it.
  if (!letters.length || letters.length > 3) return letters.join('');
  return letters.map((c, i) => (i === 0 || mark === '̅' ? c + mark : c)).join('').normalize('NFC');
}

class Unreadable extends Error {}

class Reader {
  at = 0;
  constructor(readonly source: string, readonly math: boolean, readonly depth = 0) {
    if (depth > 12) throw new Unreadable();
  }

  #inner(source: string, math = this.math): string {
    return new Reader(source, math, this.depth + 1).all();
  }

  /** The source of `{…}`, or of one letter or command. */
  #group(): string {
    while (this.source[this.at] === ' ') this.at += 1;
    const c = this.source[this.at];
    if (c === undefined) throw new Unreadable();
    if (c === '{') {
      let open = 0;
      const start = this.at + 1;
      for (let i = this.at; i < this.source.length; i += 1) {
        if (this.source[i] === '\\') i += 1;
        else if (this.source[i] === '{') open += 1;
        else if (this.source[i] === '}' && (open -= 1) === 0) {
          this.at = i + 1;
          return this.source.slice(start, i);
        }
      }
      throw new Unreadable();
    }
    if (c === '\\') {
      const command = /^\\(?:[a-zA-Z]+|.)/.exec(this.source.slice(this.at))?.[0] ?? c;
      this.at += command.length;
      // `x^\mathrm{T}` takes the group of the command too.
      if (WRAPPERS.has(command.slice(1)) && this.source[this.at] === '{') return `${command}{${this.#group()}}`;
      return command;
    }
    const letter = String.fromCodePoint(this.source.codePointAt(this.at)!);
    this.at += letter.length;
    return letter;
  }

  #optional(): string | null {
    if (this.source[this.at] !== '[') return null;
    const end = this.source.indexOf(']', this.at);
    if (end < 0) throw new Unreadable();
    const text = this.source.slice(this.at + 1, end);
    this.at = end + 1;
    return text;
  }

  #command(): string {
    const name = /^[a-zA-Z]+\*?/.exec(this.source.slice(this.at))?.[0];
    if (!name) {
      const c = this.source[this.at] ?? '';
      this.at += 1;
      if (!this.math && ACCENTS[c]) return accent(this.#inner(this.#group()), ACCENTS[c]);
      if (c === '\\' || c === ' ' || c === ',' || c === ';' || c === ':' || c === '/') return ' ';
      if (c === '!' || c === '-' || c === '(' || c === ')' || c === '[' || c === ']') return '';
      if (c === '|') return '‖';
      return c; // \% \$ \& \# \_ \{ \}
    }
    this.at += name.length;
    const word = name.replace('*', '');
    const spaced = this.source[this.at] === ' ';
    if (GREEK[word] !== undefined || SYMBOLS[word] !== undefined || FUNCTIONS.has(word)) {
      const out = GREEK[word] ?? SYMBOLS[word] ?? word;
      // TeX eats the space after a command. A function name needs one before a letter.
      if (spaced) while (this.source[this.at] === ' ') this.at += 1;
      if (out === '' || GREEK[word] !== undefined) return out + (spaced && !this.math && GREEK[word] !== undefined ? ' ' : '');
      if (FUNCTIONS.has(word)) return /[\p{L}\p{N}\\]/u.test(this.source[this.at] ?? '') ? `${out} ` : out;
      return this.math && /[≤≥≠≈∼≃≅≡∝≲≳∈∉⊂⊆⊃→←↔⇒⟹⇔⟺↦×±⟶≪≫]/.test(out) ? ` ${out} ` : out;
    }
    if (word === 'frac' || word === 'tfrac' || word === 'dfrac') {
      const part = () => {
        const text = this.#inner(this.#group()).trim();
        return /^[\p{L}\p{N}\p{M}.²³₀-₉]+$/u.test(text) ? text : `(${text})`;
      };
      const top = part();
      return `${top}/${part()}`;
    }
    if (word === 'sqrt') {
      const root = this.#optional();
      const text = this.#inner(this.#group()).trim();
      return `${root ? script(this.#inner(root), true) : ''}√${[...text].length === 1 || /^\d+$/.test(text) ? text : `(${text})`}`;
    }
    if (word === 'not') return `${this.#inner(this.#group())}̸`;
    if (word === 'href') {
      this.#group();
      return this.#inner(this.#group(), false);
    }
    if (word === 'begin' || word === 'end' || word === 'cite' || word === 'ref' || word === 'label') throw new Unreadable();
    if (ACCENTS[word]) return accent(this.#inner(this.#group()), ACCENTS[word]);
    if (word === 'textsuperscript' || word === 'textsubscript') return script(this.#inner(this.#group()), word === 'textsuperscript');
    if (WRAPPERS.has(word)) {
      const raw = this.#group();
      const text = this.#inner(raw, this.math && !word.startsWith('text') && word !== 'mbox' && word !== 'hbox');
      if (word === 'mathbb' || word === 'mathds') return shift(text, DOUBLE, 0x1d538, 0x1d552, 0x1d7d8);
      if (word === 'mathcal' || word === 'mathscr') return shift(text, SCRIPT, 0x1d49c, 0x1d4b6);
      if (word === 'mathfrak') return shift(text, FRAKTUR, 0x1d504, 0x1d51e);
      return text;
    }
    throw new Unreadable();
  }

  all(): string {
    let out = '';
    while (this.at < this.source.length) {
      const c = this.source[this.at]!;
      if (c === '\\') {
        this.at += 1;
        out += this.#command();
      } else if (c === '{') out += this.#inner(this.#group());
      else if (c === '}') throw new Unreadable();
      else if (c === '~') {
        out += ' ';
        this.at += 1;
      } else if (this.math && (c === '^' || c === '_')) {
        this.at += 1;
        out += script(this.#inner(this.#group()), c === '^');
      } else if (this.math && c === "'") {
        out += '′';
        this.at += 1;
      } else if (this.math && c === '-') {
        out += '−';
        this.at += 1;
      } else if (this.math && c === '&') {
        out += ' ';
        this.at += 1;
      } else {
        out += c;
        this.at += 1;
      }
    }
    return out;
  }
}

function convert(source: string, math: boolean): string | null {
  try {
    return new Reader(source, math).all();
  } catch (error) {
    if (error instanceof Unreadable) return null;
    throw error;
  }
}

/** Math between `$…$`, `$$…$$`, `\(…\)` or `\[…\]`. A `\$` is money, and so is one before a digit: "$5 and $7". */
const MATH = /\$\$([^$]+)\$\$|\$((?:\\.|[^$\\])+)\$(?!\d)|\\\(([\s\S]+?)\\\)|\\\[([\s\S]+?)\\\]/g;

/** Text outside of math. Only the parts with TeX change. */
function prose(source: string): string {
  const quoted = source.replace(/``/g, '“').replace(/''/g, '”').replace(/(^|[^-])---(?!-)/g, '$1—').replace(/(\d)--(?=\d)/g, '$1–');
  if (!/[\\{}~]/.test(quoted)) return quoted;
  const whole = convert(quoted, false);
  if (whole !== null) return whole;
  // One bad command must not spoil the rest: try word by word.
  return quoted.split(/(\s+)/).map((word) => (/[\\{}~]/.test(word) ? (convert(word, false) ?? word) : word)).join('');
}

const CACHE = new Map<string, string>();

export function tex(source: string | null | undefined): string {
  if (!source) return '';
  if (!/[\\$`{}~]|--|''/.test(source)) return source;
  const known = CACHE.get(source);
  if (known !== undefined) return known;
  let out = '';
  let last = 0;
  for (const match of source.matchAll(MATH)) {
    out += prose(source.slice(last, match.index));
    const inner = match[1] ?? match[2] ?? match[3] ?? match[4] ?? '';
    out += convert(inner, true)?.replace(/\s+/g, ' ').trim() ?? match[0];
    last = match.index + match[0].length;
  }
  out += prose(source.slice(last));
  if (CACHE.size > 5000) CACHE.clear();
  CACHE.set(source, out);
  return out;
}
