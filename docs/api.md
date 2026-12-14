# PIDS API contract

This file is the contract between the server (`crates/pids-server`) and the web interface (`web`).
JSON uses snake_case. Times are RFC 3339 UTC strings. Sizes are bytes. "null" in a description
means that the field is always there and can be null.

Every `/api/*` route needs the session cookie (`pids_session`, HttpOnly, SameSite=Strict), except
`POST /api/login` and `GET /api/health`. Without it: `401 unauthorized`. An unknown `/api/*` path or
method gives `404 not_found`. Every `/api/*` answer has `Cache-Control: no-store`.

Every non-GET request needs `Content-Type: application/json` (send `{}` when there is no body), else
`415 unsupported_media_type`. A foreign `Origin` (host:port differs from `Host`) or a `Sec-Fetch-Site`
other than `same-origin`/`none` gives `403 forbidden_origin`.

## Errors

`{"error":{"code":"storage_unavailable","message":"The marker file is missing."}}`

| Status | Codes |
|---|---|
| 400 | `invalid_request`, `invalid_path`, `path_not_allowed`, `invalid_key` |
| 401 | `unauthorized`, `invalid_password` |
| 403 | `forbidden_origin` |
| 404 | `not_found`, `paper_not_found` |
| 409 | `invalid_state`, `not_initialized`, `scholar_key_missing` |
| 415 | `unsupported_media_type` |
| 429 | `rate_limited` (login; with `Retry-After`) |
| 502 | `source_unavailable` (arXiv or SerpApi did not answer, or gave an answer that is not usable) |
| 503 | `storage_unavailable`, `source_rate_limited` (with `Retry-After`) |
| 500 | `internal` |

## Session and health

- `POST /api/login` `{"password":"..."}` -> 204 + cookie. 401 `invalid_password`. 5 wrong tries/minute/address -> 429.
- `POST /api/logout` -> 204, clears the cookie.
- `GET /api/health` -> `{"status":"ok","service":"pids","version":"0.1.0"}`

## Paper

```json
{"key":"arxiv:1706.03762v7","source":"arxiv","arxiv_id":"1706.03762","version":7,
 "title":"Attention Is All You Need","authors":["Ashish Vaswani","Noam Shazeer"],
 "abstract":"The dominant sequence...","published":"2017-06-12T17:57:34Z","updated":"2023-08-02T00:41:18Z",
 "year":2017,"primary_category":"cs.CL","categories":["cs.CL","cs.LG"],
 "doi":null,"journal_ref":null,"comment":"15 pages, 5 figures",
 "page_url":"https://arxiv.org/abs/1706.03762v7","pdf_url":"https://arxiv.org/pdf/1706.03762v7"}
```

- `source`: `arxiv` | `web`. A `web` paper is a direct PDF link, usually found with Google Scholar.
- `key` identifies a paper in PIDS. `arxiv:<id>v<version>`, or `web:<first 16 hex of the SHA-256 of pdf_url>`.
- For `web`: `arxiv_id`, `version`, `published`, `updated`, `primary_category`, `comment` are null, and
  `categories` is `[]`. `year`, `abstract`, `doi`, `journal_ref`, `page_url` can be null, `authors` can be `[]`.
- Old arXiv ids have a slash: `cond-mat/0011267`.
- All text comes from strangers. The client shows it as text, never as HTML. Titles and abstracts can contain TeX (`$x^2$`).

## arXiv

`GET /api/search` -> `{"items":[Paper],"total":12345,"start":0,"next_start":25}` (`next_start` null at the end)

| Parameter | Meaning |
|---|---|
| `q` | Words that must all occur anywhere. `"two words"` is a phrase. |
| `title`, `author`, `abstract` | The same rules, in one field. |
| `category` | `cs.LG`, or a whole archive such as `cs`. Can repeat with commas: `cs.LG,stat.ML` (any of them). |
| `from`, `to` | Years (submission date), inclusive. |
| `sort` | `relevance` (default) \| `submitted` \| `updated`; the dates are newest first. |
| `start` | Offset, default 0. The page size is 25. arXiv serves at most 10000 results of one search. |

At least one of `q`, `title`, `author`, `abstract`, `category` must be there, else 400. A text has at most 300 characters.

`GET /api/paper?id=1706.03762v7` -> `Paper`. Without `v7` it is the newest version. Unknown -> 404 `paper_not_found`.

`GET /api/match?title=...&author=...` -> `{"paper":Paper|null}`. Finds an arXiv paper with this title (compared
without case, punctuation and spaces). `author` is optional (a last name); it only has to occur in the authors.

arXiv permits one API request every 3 seconds on one connection. The server has one turn for all requests and a
cache, so an answer can take some seconds. Answers of `search` stay in the cache for 1 hour.

## Google Scholar

Google Scholar has no API and its `robots.txt` forbids automated clients, so PIDS never requests Scholar pages.
There are two ways to use it:

1. **Import** (always there): the user searches Scholar in the browser and brings the results back as BibTeX or links.
2. **Search inside PIDS** (optional): with an API key of [SerpApi](https://serpapi.com), a paid service with a free plan.

`GET /api/scholar?q=...&from=2020&to=2024&start=0` ->

```json
{"items":[{"title":"Attention is all you need","authors":["A Vaswani","N Shazeer"],"summary":"A Vaswani, N Shazeer... - Advances in neural..., 2017 - proceedings.neurips.cc",
 "snippet":"...","year":2017,"cited_by":120000,"cited_by_url":"https://scholar.google.com/...","page_url":"https://...","pdf_url":"https://...","arxiv_id":null}],
 "total":12345,"start":0,"next_start":10}
```

`year`, `cited_by`, `cited_by_url`, `page_url`, `pdf_url`, `arxiv_id`, `total` can be null. `arxiv_id` is set when a link of the result goes to arXiv.
The page size is 10. No key -> 409 `scholar_key_missing`. SerpApi refuses the key -> 400 `invalid_key`. Each search that is not in the cache (1 hour) uses one search of the SerpApi plan.

`PUT /api/scholar/key` `{"key":"..."}` -> 200 settings. The server checks the key first and saves nothing when SerpApi refuses it (400 `invalid_key`).
`DELETE /api/scholar/key` -> 200 settings. No route ever returns the key.

`POST /api/import` `{"text":"..."}` (at most 1 MiB, at most 200 entries) ->

```json
{"entries":[{"title":"Attention is all you need","authors":["Vaswani, Ashish"],"year":2017,"doi":null,"arxiv_id":"1706.03762","page_url":null,"pdf_url":null,"input":"vaswani2017attention"}],"ignored":0}
```

The text is BibTeX (as "Cite > BibTeX" and the library export of Scholar give it), or one arXiv id, arXiv link or PDF link per line, or a mix.
It only reads the text and makes no network request. All fields but `authors` and `input` can be null. `input` is the BibTeX key, or the line. `ignored` counts
lines outside BibTeX that were not understood. An entry without `arxiv_id` and `pdf_url` has no file yet: the client can ask `GET /api/match` for it.
No entry found -> 400 `invalid_request`.

## Jobs

`Job`:

```json
{"id":"uuid","paper":Paper,"state":"running","wait_reason":null,"error":null,
 "total_bytes":2215244,"done_bytes":100000,"speed_bps":500000,"attempts":1,
 "path":"/mnt/papers/2017/Vaswani 2017 - Attention Is All You Need [1706.03762v7].pdf",
 "sha256":null,"verified":null,"created_at":"...","started_at":null,"finished_at":null}
```

- In a `Job`, `paper.abstract` is always null. `GET /api/jobs/{id}` has it.
- `state`: `queued|running|done|failed|cancelled`.
- `wait_reason`: null | `storage_unavailable` | `source_rate_limited` | `network_retry`. Only for a running job.
- `error`: null or `{"code","message"}`. Codes: `paper_not_found`, `source_unavailable`, `not_a_pdf`, `too_large`, `forbidden_address`,
  `incomplete`, `insufficient_space`, `storage_unavailable`, `invalid_path`, `internal`.
- `total_bytes` is null until the source says it. `sha256` is set when the job is done.
- `verified` of a done job: `size` (the size is the one that the server announced, and the PDF has its start and its end mark) | `format` (no size was announced; only the marks were checked).
  No source gives a checksum. The ETag of arXiv looks like one (`"sha256:..."`), but it is not the SHA-256 of the file: never compare it. `sha256` is what PIDS computed.
- One job runs at a time, oldest first. Between two arXiv PDFs the server waits (see `queue.next_start_at`).

Routes:

- `GET /api/jobs` -> `{"jobs":[Job]}`, newest first.
- `POST /api/jobs` `{"items":[...]}` (1 to 100) -> 201 `{"created":[Job],"skipped":[{"index":0,"code":"duplicate_job","message":"...","job_id":"uuid"}]}`
  - Item: `{"source":"arxiv","id":"1706.03762v7"}` (the version is optional), or
    `{"source":"web","pdf_url":"https://...","title":"...","authors":[],"year":2017,"doi":null,"page_url":null}`. A `web` item whose `pdf_url` is an arXiv PDF becomes an arXiv item.
  - A paper that has a job that is not cancelled is skipped (`duplicate_job`, with the `job_id`). An arXiv id that does not exist is skipped (`paper_not_found`, `job_id` null). A bad
    item is skipped (`invalid_request`). 201 also when all are skipped.
  - No paper folder is configured -> 409 `not_initialized`. arXiv does not answer -> 502/503 and nothing is created.
- `GET /api/jobs/{id}` -> `Job` with the abstract.
- `POST /api/jobs/{id}/cancel` (queued, running) · `retry` (failed, cancelled) -> 200 `Job`, else 409 `invalid_state`. `retry` also gives `invalid_state` if another job has the same paper. `retry` moves the job to the paper folder of the settings.
- `DELETE /api/jobs/{id}` (done, failed, cancelled) -> 204. Files stay on the storage.
- `GET /api/jobs/{id}/pdf` -> the PDF file (`application/pdf`, inline). Only for a done job, else 409 `invalid_state`. File gone -> 404. Storage gone -> 503. Supports one `Range`; a range outside the file gives 416.
- `GET /api/bibtex` -> `text/plain`, BibTeX of all done jobs, oldest first. `?id=<uuid>` (can repeat with commas) gives only these jobs, in any state.
- `POST /api/queue/pause` · `POST /api/queue/resume` -> 200 `Queue`. A pause lets the running job finish and starts no other. It survives a restart.

`Queue`: `{"paused":false,"next_start_at":null}`. `next_start_at` is the time when the next arXiv PDF can start, while the queue waits for it.

Files of a done job, in `<paper folder>/<year or "undated">/`: `<name>.pdf`, `<name>.bib`, `<name>.json` (the `Paper`).
`<name>` is `<last name of the first author> <year> - <title> [<arXiv id and version, or hash>]`, without characters that a file system refuses, at most 180 bytes.

## Settings and storage

`GET /api/settings` -> `{"paper_path":"/mnt/papers","allowed_roots":["/mnt"],"scholar_key_set":true,"scholar_key_source":"ui","scholar_searches_left":240,"version":"0.1.0"}`

`paper_path` is null until the first configuration. `scholar_key_source`: `ui` | `env` | null. A saved key wins over `PIDS_SERPAPI_KEY`. `scholar_searches_left` is the last known value, or null.
`PUT /api/settings` `{"paper_path":"/mnt/papers"}` -> the same shape. The path must be absolute, below an allowed root and initialized (else 409 `not_initialized`). New jobs use it; old jobs keep their folder. A job whose folder is not the one of the settings waits at most 10 minutes for its storage, then it fails with `storage_unavailable`, so that it does not hold up the queue.

`POST /api/storage/test` `{"path":"/mnt/papers"}` -> `{"path":"/mnt/papers","exists":true,"writable":true,"initialized":false,"filesystem":"nfs","is_network":true,"free_bytes":1,"total_bytes":2,"message":null}`
`POST /api/storage/initialize` `{"path":"/mnt/papers"}` -> the same shape. It writes the marker `.pids-root`. The folder must exist; it is never created.
`GET /api/storage` -> `{"state":"ok|not_configured|not_initialized|unavailable","path":null,"free_bytes":null,"total_bytes":null,"message":null}`

## Events

`GET /api/events` (`text/event-stream`), at most 2 progress updates per second.

- `snapshot` `{"jobs":[Job],"storage":Storage,"queue":Queue}`: first on every connection, and again after a client fell behind.
- `job` `Job`: created or changed. `job_removed` `{"id":"uuid"}`. `storage` `Storage`. `queue` `Queue`.
- `ping` `{}`: every 15 s.

The stream ends with the session and when the server stops.

## Web interface

Every path outside `/api` is a file of the web interface from the binary. `/` is `index.html`; another path must name a real file, else 404 (the interface uses a hash router).
Every answer has a strict `Content-Security-Policy`: `default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; img-src 'self' blob: data:; font-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'` (PDF.js in the reader needs the additions), and `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `X-Frame-Options: DENY`.

## Configuration (environment)

| Variable | Default | Meaning |
|---|---|---|
| `PIDS_PASSWORD` | required | Password of the interface |
| `PIDS_BIND` | `127.0.0.1:8760` | Address and port |
| `PIDS_DATA_DIR` | `./data` | Database `pids.db`, saved key `serpapi_key` (both mode 0600), temporary downloads |
| `PIDS_ALLOWED_ROOTS` | `/mnt` | Colon-separated folders that can contain the paper folder |
| `PIDS_SERPAPI_KEY` | not set | SerpApi key |
| `PIDS_ARXIV_DELAY_SECS` | `15` | Pause between two arXiv PDFs. 15 is the `Crawl-delay` of arXiv; 3 is the smallest value |
| `PIDS_ARXIV_API_BASE`, `PIDS_ARXIV_BASE`, `PIDS_SERPAPI_BASE` | `https://export.arxiv.org`, `https://arxiv.org`, `https://serpapi.com` | Other addresses, for tests. When `PIDS_ARXIV_BASE` is not the default, PDFs of arXiv papers come from it, and `PIDS_ARXIV_DELAY_SECS` can be 0 |
| `RUST_LOG` | `info` | Log level |
