# Design of the PIDS interface

PIDS is sunlight through a prism. HGDS, its sister in the Helios family, is the sun itself. The code is in `web/`:
Svelte 5 runes, Tailwind 4, Vite. All colors are tokens in `web/src/app.css`, and all text is in `web/src/lib/strings.ts`.

## The idea

**The interface has no color of its own.** It is ink on cool paper, or a graphite darkroom. Color enters only with

1. **the papers:** each field of science (arXiv archive) has one hue, in spectral order from red to violet;
2. **the sun:** amber, for focus, for waiting, and in the logo;
3. **states:** green, red and blue, always with an icon and words.

So a list of papers is the most colorful thing on a page, and color always says what a paper is about. It never says it
alone: the name or the id of the category is beside it. The main button is white light, ink by day and white by night.

## The spectral signature

Papers have no cover, so PIDS draws one: a band in the hues of the categories, with lines like those of Fraunhofer. The
lines come from a hash of the paper's key without its version (`lib/signature.ts`). One paper always has one signature.

- Light theme: **absorption**, dark lines on a band of color.
- Dark theme: **emission**, bright lines on black.

The signature is also the progress bar of a download: the spectrum develops from left to right. It is decoration for a
screen reader, and the number is in a `progressbar`.

## Color for a field

An element sets `--h` (the hue, from `lib/arxiv.ts`) and the class `hued`. It then gets `--hued-solid`, `--hued-ink`,
`--hued-soft` and `--hued-band`. Their lightness and chroma belong to the theme and are equal for all hues, so every field
has the same weight and the contrast can be tested. Papers from other sites use `hued-none`, a neutral gray.

## Type

| Use | Font |
|---|---|
| Titles, abstracts, page titles | Source Serif 4, with optical sizes and Greek |
| Controls, facts, labels | Instrument Sans |
| Paths, hashes, keys | IBM Plex Mono |

The fonts are in the build. TeX in titles and abstracts becomes Unicode (`lib/tex.ts`). What has no good Unicode form stays
as its source, because half a formula is worse than none.

## Layout

- From 1024 px a rail with names, from 768 px a narrow rail, below that tabs at the bottom.
- Lists have hairlines, not cards. Cards are only for the running paper and for forms.
- Filters, the search and the page are in the address. View preferences, recent searches and reading places are in the
  browser. Nothing secret is ever there.

## Decisions about behavior

- **arXiv allows one request in 3 s.** PIDS searches on Enter, never on a key press, and shows why it waits. Filters that
  need several choices have an Apply button, so they cost one request.
- **Google Scholar without a key is a path, not an error:** search there, copy BibTeX, paste it in Import.
- **The pause between downloads is a courtesy** and the countdown says so.
- **A failed download has a cause and a next step.** The message of the server is in the details.
- **The library is virtual.** Only the visible rows exist, so 2000 papers stay fast. The overview is made of the filters:
  click a year or a field.
- **A hidden tab closes the event stream.** Browsers allow six connections for each server.
- **A BibTeX key never changes.** Before a download the client writes BibTeX (`lib/bibtex.ts`) by the rules of the server.
  `e2e/bibtex.server.json` is real output of the server code: make it new when `sources/bibtex.rs` changes.
- `verified` says what was really checked (`size` or `format`). The interface never claims more.

## The reader

PDF.js (legacy build), loaded only when a paper opens. It has its own toolbar and its own small `viewer.css`.

- Files are from strangers: no scripts and no forms. Links open only for http and https, with `noopener noreferrer`.
- The surroundings are always dark. The page is bright, dim or dark.
- It draws without `OffscreenCanvas` in the worker, and it has its own help for a selection that starts in the margin.
  WebKitGTK (the desktop app) needs both.
- Left and right turn the page. On a page that is wider than the screen they move it, and `n` and `p` turn it.
- After a jump to a reference there is a way back. The page is remembered for each paper.

## Rules for changes

- Text from the API is only ever a text node. Never use `{@html}`. Links go through `safeUrl`.
- No requests to other origins, no inline scripts: the CSP in `docs/api.md` forbids them.
- Text has a contrast of 4.5:1 or more, graphics 3:1. `e2e/contrast.spec.ts` checks the tokens and all hues in both themes.
- Motion only explains a change, and stops with `prefers-reduced-motion`.

## Work on it

```sh
VITE_MOCK=1 pnpm dev                 # no server needed; password "sunrise"
# http://localhost:5173/?scenario=problems&freeze=1#/downloads
pnpm check && pnpm build && pnpm exec playwright test
PIDS_BROWSER=webkit pnpm exec playwright test reader dist  # the engine family of the desktop app
node e2e/shots.mjs OUT_DIR [FILTER]  # screenshots of all screens, widths and themes
```

The scenarios are in `web/src/mock/index.ts`.
