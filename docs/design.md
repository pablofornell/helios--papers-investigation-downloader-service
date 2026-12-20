# Design of the PIDS interface

PIDS is a card catalogue. Before computers, scientists indexed papers on edge-notched index cards (McBee cards): a row
of holes along the edge, some punched open into notches, and a needle through a stack found every card with the same
notch. Libraries filed their cards in oak drawers. The code is in `web/`: Svelte 5 runes, Tailwind 4, Vite. All colors
are tokens in `web/src/app.css`, and all text is in `web/src/lib/strings.ts`.

## The idea

- **Each paper is an index card.** Its arXiv id or key is its call number, in the mono font (`.callno`).
- **The interface is paper and ink.** Light: warm archival paper and iron-gall ink, blue-black. Dark: the reading room
  at night, deep ink-navy and warm off-white. Never a cold, neutral gray.
- **One accent: the library stamp.** Vermilion by day, a warm coral by night. It marks focus, the main action and the
  current place, and the "In your library" stamp, and nothing else. Most screens have one or two stamped things.
- **Fields of science have hues.** Each field (arXiv archive) has one hue (`lib/arxiv.ts`). It appears small: a tab on a
  card, the bar of a category tag. The name or the id of the category is always beside it.
- **States have colors, icons and words:** ok (green), warn (ochre), danger (crimson), info (blue). Never a color alone.

## Tokens

All in `web/src/app.css`, for `:root` (light) and `[data-theme='dark']`. Tailwind gets them as colors: `bg-surface`,
`text-ink-2`, `border-line`, `text-stamp-ink`, `bg-warn-soft`, and so on.

| Token | Light | Dark | Use |
|---|---|---|---|
| `bg` | `#f6f2ea` | `#0f151f` | The page |
| `sunk` | `#efe9de` | `#0a0e17` | The rail, wells, scenes, code |
| `surface` | `#fefdf9` | `#181e2a` | Cards, controls, dialogs |
| `raised` | `#e9e3d8` | `#222936` | Hover and chosen rows |
| `line` / `line-strong` | `#dfd8ce` / `#bfb6aa` | `#2a313d` / `#434b59` | Hairlines / borders of controls |
| `control` | `#887f72` | `#79818e` | Edges of inputs and checkboxes (3:1) |
| `ink` / `ink-2` / `ink-3` | `#161f30` / `#353d4d` / `#565e6c` | `#efebe1` / `#d0cabf` / `#a7a095` | Text: main, secondary, quiet |
| `act` / `act-hover` / `on-act` | `#962c18` / `#7f2213` / `#fefdfa` | `#eb8464` / `#f59a76` / `#0c121b` | The main button (`.btn-primary`) |
| `stamp` | `#b73b20` | `#ec7859` | Marks: the current nav item, the progress rule, focus |
| `stamp-ink` | `#9d2f19` | `#f89d79` | Text and icons in the stamp color |
| `stamp-soft` / `stamp-line` | `#fbe9df` / `#f0b9a5` | `#371b16` / `#6c362a` | A stamped area and its edge |
| `focus` | = `stamp` | `#ee8361` | The focus ring |
| `ok`, `warn`, `danger`, `info` | `#1b683e`, `#81520a`, `#a8203d`, `#285994` | `#77d199`, `#e8bd6d`, `#f58a93`, `#8ebff3` | State text and icons. Each has `-soft` (background) and `-line` (edge) |
| `danger-solid` / `-hover` / `on-danger` | `#a8203d` / `#900d30` / `#fefdfa` | `#af283d` / `#9a1c32` / `#fdfcf9` | `.btn-solid-danger` |
| `hue-solid`, `hue-ink`, `hue-soft`, `hue-band` | `0.6 0.14`, `0.43 0.1`, `0.94 0.03`, `0.875 0.07` | `0.75 0.13`, `0.84 0.08`, `0.26 0.035`, `0.31 0.07` | Lightness and chroma of a field hue, see below |
| `hole` / `hole-rim` / `notch` | `sunk` / `line-strong` / `ink-3` | same names | The edge of a card |
| `paper` / `paper-ink` / `paper-line` | `#fefdf9` / `#565e6c` / `#dfd8ce` | `#d3ccbf` / `#3d4454` / `#b3ab9d` | Pictures of cards: in the dark they are lit paper |
| `drawer` / `drawer-edge` / `drawer-inside` / `brass` | `#dcc7af` / `#bb9f84` / `#eadcc9` / `#b89a5a` | `#3e2f23` / `#5c493a` / `#32261c` / `#9c834b` | The oak drawer and its brass |
| `shadow-ctl`, `shadow-card`, `shadow-lift`, `shadow-pop` | | | A control, a card at rest, a card under the pointer, a dialog or menu |
| `scrim` | | | Behind a dialog |

Radii (`rounded-*`): `tag` 4 px, `ctl` 6 px, `card` 10 px, `modal` 14 px. Spacing is the Tailwind scale (0.25 rem).
Text sizes: `text-2xs` 12, `text-xs` 13, `text-sm` 14, `text-base` 15 px. The theme color of the browser bar is `bg`
(`index.html`, `public/theme.js`, `state/theme.svelte.ts`).

## Component classes

In `app.css`, layer `components`. Use them before you write new styles.

- **Buttons:** `.btn` (quiet, on surface), `.btn-primary` (the stamp; one for each view), `.btn-danger` (outline),
  `.btn-solid-danger` (confirm a removal), `.btn-ghost` (toolbars). Sizes `.btn-sm` (2 rem), default (2.25 rem),
  `.btn-lg` (2.75 rem); `.btn-icon` makes it square. `aria-pressed="true"` shows a toggle that is on.
- **Fields:** `.input` (also for `textarea` and `select`, 2.5 rem, 16 px text), `.label` above it, `.hint` below it.
  `aria-invalid="true"` gives the danger edge. Checkboxes and radios are styled in the base layer.
- **Choices:** `.pill` (a filter, "Label Value", `data-active` when in use), `.chip` (a removable or toggled choice:
  `aria-pressed`, `aria-checked` or `data-active`), `.segmented` (choices side by side; the items carry
  `aria-pressed`, `aria-checked`, `aria-current` or `aria-selected`).
- **Facts:** `.fact` (a small framed fact: "v2", "PDF"), `.stamp-label` (a state a paper has, as a rubber stamp, in
  capitals: always words), `.badge` (a count), `.badge-ink` (a strong count), `.badge-stamp` (one that needs attention),
  `.kbd` (a key).
- **Surfaces:** `.card` (an index card: forms, the running paper, panels), `.card-rule` (the red line under the head of
  a card: put it on the head), `.well` (a sunk box for code or a path), `.hairlines` (a list with hairlines between
  and around its items), `dialog.modal`.
- **Type:** `.page-title` (serif, 28 to 32 px), `.section-title`, `.title` (serif titles of papers), `.prose`
  (abstracts), `.eyebrow` (a quiet label), `.label-caps` (small capitals of a drawer label), `.callno` (mono: ids,
  keys, hashes), `.link`, `.nums` (tabular figures).
- **Other:** `.frame` (the width of a page), `.skeleton` (loading), `.proxy-input`, `.hued` / `.hued-none`.

States change colors and shadows only, never sizes, so nothing moves.

## Components of the system

| Component | Props | What it is |
|---|---|---|
| `Logo` | `size` | The mark: an edge-notched card, three holes, one notch that points down, the red rule. Paper in both themes. `public/favicon.svg`, `apps/desktop/ui/logo.svg` and `apps/desktop/icon.svg` are the same drawing |
| `Signature` | `paper`, `direction` (`bottom` column at the left edge, default; `right` row at the top edge), `value?`, `spread?`, `tab?`, `class` | The notch mark of a paper. It fills its box; give it a size |
| `SignatureProgress` | `paper`, `value` (0 to 1, or `null` when unknown), `direction`, `label?`, `class` | A progress of one paper. With `label` it is a `progressbar` |
| `DrawerScene` | `paper?`, `value` (0 to 1 or `null`), `active`, `class` | The card going down into a drawer. Without a paper: the picture of the sign-in page |
| `FieldIndex` | | The start of Discover: a cabinet with one drawer for each field |
| `JobHero` | `job` | The running paper on Downloads |
| `NowRunning`, `StorageStatus` | `compact`, `class` | The small card of the queue and the storage state in the rail |
| `EmptyState` | `title`, `text`, `detail?`, `tone` (`calm`, `error`), `level`, children | A blank index card; an error has a stamp across it |
| `ErrorState` | `error`, `title?`, `text?`, `onretry?` | An `EmptyState` for an API error |
| `Notice` | `tone` (`info`, `ok`, `warn`, `danger`), `title`, `live`, children, `actions` | A message in the page |
| `Waiting` | `source`, `oncancel` | A slow search: a card punched hole by hole |
| `Dialog`, `ConfirmDialog`, `Popover`, `Toasts`, `Banners`, `FirstRun`, `Spinner` | | As their names say |

## The notch mark

Papers have no cover, so PIDS draws the edge of their card (`lib/signature.ts`, `Signature.svelte`): a tab in the hue of
the main category, then 16 holes. Four to seven of them are punched into notches. Which ones comes from a hash of the key
without its version, so one paper always has the same edge, in every version and on every screen.

- The thickness of its box sets the size of the holes, at most 10 px. It is quiet: rims in `hole-rim`, notches in
  `notch`, and the only color is the small tab.
- It repeats what the title and the categories say, so it is hidden from screen readers.
- As a progress the notches are punched from the start to the end of the edge, and a rule in `stamp` fills below them.
  The number is always written near it, and the bar is a `progressbar` with the number. A box thinner than 9 px shows
  only the rule (the reading progress of the reader).

## The drawer

`DrawerScene` is the picture of a download. The card of the paper, with its call number and its notches, waits above an
oak drawer. While the file comes, it goes down among the filed cards, and its holes are punched as it goes. When the
download waits (the pause between two papers, a paused queue, storage that is away) the card stands still above the
drawer. The movement is one transition of the position, and stops with reduced motion. The sign-in page shows the same
drawer, still, beside the form.

## Color for a field

An element sets `--h` (the hue, from `lib/arxiv.ts`) and the class `hued`. It then gets `--hued-solid`, `--hued-ink`,
`--hued-soft` and `--hued-band`. Their lightness and chroma belong to the theme and are equal for all hues, so every field
has the same weight and the contrast can be tested. Papers from other sites use `hued-none`, which is ink. Use the hue
for small marks: a tab, a bar, a dot. Large areas of many hues side by side are not allowed.

## Type

| Use | Font |
|---|---|
| Titles, abstracts, page titles | Source Serif 4, with optical sizes and Greek |
| Controls, facts, labels | Instrument Sans |
| Call numbers: ids, paths, hashes, keys | IBM Plex Mono |

The fonts are in the build. TeX in titles and abstracts becomes Unicode (`lib/tex.ts`). What has no good Unicode form stays
as its source, because half a formula is worse than none.

## Layout

- From 1024 px a rail with names, from 768 px a narrow rail with small names, below that a bar above and tabs below.
  The rail is the cabinet (`sunk`); the current page is a card pulled forward with the stamp on its left edge. On a
  phone the current tab has the stamp above it.
- Lists have hairlines, not cards. Cards are for the running paper, forms and panels.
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

## The desktop app

The setup page (`apps/desktop/ui/`) is plain HTML and CSS with the same tokens: one index card with a row of holes, the
mark, and the red rule under its head. The app icon is the mark on an ink tile. Make the icons new from
`apps/desktop/icon.svg` with `cargo tauri icon apps/desktop/icon.svg -o <folder>`, and copy only the files that
`tauri.conf.json` lists.

## Rules for changes

- Text from the API is only ever a text node. Never use `{@html}`. Links go through `safeUrl`.
- No requests to other origins, no inline scripts: the CSP in `docs/api.md` forbids them.
- Text has a contrast of 4.5:1 or more, graphics 3:1. `e2e/contrast.spec.ts` checks the tokens and all hues in both
  themes. A new token for text or marks goes into that test.
- One accent. The stamp is for focus, the main action and the current place. A new use needs a reason.
- Motion only explains a change, and stops with `prefers-reduced-motion`.
- Keep to the card catalogue. The pictures of the other Helios projects belong to them.

## Work on it

```sh
VITE_MOCK=1 pnpm dev                 # no server needed; password "catalogue"
# http://localhost:5173/?scenario=problems&freeze=1#/downloads
pnpm check && pnpm build && pnpm exec playwright test
PIDS_BROWSER=webkit pnpm exec playwright test reader dist  # the engine family of the desktop app
node e2e/shots.mjs OUT_DIR [FILTER]  # screenshots of all screens, widths and themes
```

The scenarios are in `web/src/mock/index.ts`.
