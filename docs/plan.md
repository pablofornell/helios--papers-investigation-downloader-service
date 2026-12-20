# PIDS build plan

PIDS (Papers Investigation Downloader Service) finds scientific papers and downloads them to a
folder on your network. It is the HGDS idea, changed for papers.

## 1. Analysis

| Topic | HGDS (models) | PIDS (papers) | Result for the design |
|---|---|---|---|
| File size | Many GB | 1 to 50 MB | No pause or resume of bytes. Download to local disk, check, then copy |
| Number | Few | Many | Batch add, import, library search, BibTeX export |
| Checksum | Always known | No source gives one (the arXiv ETag is not the file hash) | Check size and PDF marks; show the check level |
| Source host | One | Any host (web PDFs) | Refuse private network addresses (SSRF) |
| After the download | Data preview | Reading | A PDF reader in the app |

## 2. Decisions

1. Same technologies as HGDS: Rust (axum, SQLite), Svelte 5 + Tailwind 4, Tauri 2 desktop app.
2. arXiv: official API, one request in 3 s, one connection. 15 s between PDFs (its Crawl-delay).
3. Google Scholar: no scraper. Its robots.txt forbids it. PIDS has two permitted ways:
   import of BibTeX or links (free), and search in the app with an optional SerpApi key.
4. One job = one paper. One job at a time, oldest first. The queue can pause.
5. Each paper gives 3 files: PDF, BibTeX, JSON. Folder: one for each year.
6. Files are written only when the marker `.pids-root` is there (the share is mounted).
7. Port 8760 and cookie `pids_session`, so HGDS and PIDS can run on one host.
8. Look: Helios family. The card catalogue: each paper is an edge-notched index card. Each field of science has a hue.
9. All builds and tests run on the Barbecue node.
10. Work is on the branch `feat/pids-mvp`. No push without the user's approval.
11. Not in the MVP: LaTeX sources (arXiv robots.txt forbids), notes, tags, many users.

## 3. Tasks

All subagents: continue until the task is complete and checked. Do not stop after a partial result.

| Task | Subagent | Reason | Inputs | Outputs | Depends on |
|---|---|---|---|---|---|
| T0 Contract and roles | Coordinator | All other tasks depend on it | Requirement, HGDS, source rules | `docs/api.md`, `docs/plan.md`, `.claude/agents/` | - |
| T1 Server | core-engineer (Opus) | Concurrency, storage faults, SSRF | `docs/api.md`, HGDS server | `Cargo.toml`, `crates/pids-server` | T0 |
| T2 Web interface | ui-designer (Opus) | Special UX/UI work | `docs/api.md`, HGDS web | `web`, `docs/design.md` | T0 |
| T3 Deploy, CI, README | scaffolder (Haiku) | Mechanical changes | HGDS files, `docs/api.md` | `deploy`, `.github`, `README.md`, `docs/DEPLOY.md` | T0 |
| T4 Desktop app | implementer (Sonnet) | Small port with security rules | HGDS `apps/desktop` | `apps/desktop` | T1, T2 |
| T5 Integration | Coordinator | Proof stays with the coordinator | T1, T2, T3 | Real download, screenshots | T1, T2, T3 |
| T6 Review | reviewer (Opus), server and web | A fresh view | Code and contract | Ranked findings | T5 |
| T7 Corrections, final check | Authors of each part, coordinator | They have the context | Findings | Corrected code, commits | T4, T6 |

## 4. Done means

- Server: rustfmt, clippy without warnings, tests pass on the node.
- Web: type check, build, Playwright tests pass on the node. Screenshots checked in both themes.
- A real paper goes from search to the folder, and opens in the reader.
- Deploy files and README agree with the real program.
