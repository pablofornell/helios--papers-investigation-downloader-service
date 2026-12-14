// The server contract: docs/api.md.

export interface Paper {
  /** `arxiv:<id>v<version>` or `web:<hash>`. */
  key: string;
  source: 'arxiv' | 'web';
  arxiv_id: string | null;
  version: number | null;
  title: string;
  authors: string[];
  /** Always null in a list of jobs. */
  abstract: string | null;
  published: string | null;
  updated: string | null;
  year: number | null;
  primary_category: string | null;
  categories: string[];
  doi: string | null;
  journal_ref: string | null;
  comment: string | null;
  page_url: string | null;
  pdf_url: string;
}

export type SortKey = 'relevance' | 'submitted' | 'updated';

export interface Page<T> {
  items: T[];
  total: number | null;
  start: number;
  next_start: number | null;
}

export interface ScholarItem {
  title: string;
  authors: string[];
  summary: string | null;
  snippet: string | null;
  year: number | null;
  cited_by: number | null;
  cited_by_url: string | null;
  page_url: string | null;
  pdf_url: string | null;
  arxiv_id: string | null;
}

export interface ImportEntry {
  title: string | null;
  authors: string[];
  year: number | null;
  doi: string | null;
  arxiv_id: string | null;
  page_url: string | null;
  pdf_url: string | null;
  /** The BibTeX key, or the line. */
  input: string;
}

export interface ImportResult {
  entries: ImportEntry[];
  ignored: number;
}

export type JobState = 'queued' | 'running' | 'done' | 'failed' | 'cancelled';
export type WaitReason = 'storage_unavailable' | 'source_rate_limited' | 'network_retry';

export interface Job {
  id: string;
  paper: Paper;
  state: JobState;
  wait_reason: WaitReason | null;
  error: { code: string; message: string } | null;
  total_bytes: number | null;
  done_bytes: number;
  speed_bps: number;
  attempts: number;
  path: string | null;
  /** What PIDS computed. No source gives a checksum to compare it with. */
  sha256: string | null;
  /** `size`: the announced size arrived. `format`: no size was announced, only the PDF marks were checked. */
  verified: 'size' | 'format' | null;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
}

export type JobAction = 'cancel' | 'retry';

export type NewItem =
  | { source: 'arxiv'; id: string }
  | {
      source: 'web';
      pdf_url: string;
      title: string;
      authors: string[];
      year: number | null;
      doi: string | null;
      page_url: string | null;
    };

export interface Skipped {
  index: number;
  code: string;
  message: string;
  job_id: string | null;
}

export interface Queue {
  paused: boolean;
  next_start_at: string | null;
}

export type StorageState = 'ok' | 'not_configured' | 'not_initialized' | 'unavailable';

export interface Storage {
  state: StorageState;
  path: string | null;
  free_bytes: number | null;
  total_bytes: number | null;
  message: string | null;
}

export interface StorageTest {
  path: string;
  exists: boolean;
  writable: boolean;
  initialized: boolean;
  filesystem: string | null;
  is_network: boolean;
  free_bytes: number | null;
  total_bytes: number | null;
  message: string | null;
}

export interface Settings {
  paper_path: string | null;
  allowed_roots: string[];
  scholar_key_set: boolean;
  scholar_key_source: 'ui' | 'env' | null;
  scholar_searches_left: number | null;
  version: string;
}

export interface Snapshot {
  jobs: Job[];
  storage: Storage;
  queue: Queue;
}

export type ErrorCode =
  | 'invalid_request'
  | 'invalid_path'
  | 'path_not_allowed'
  | 'invalid_key'
  | 'unauthorized'
  | 'invalid_password'
  | 'forbidden_origin'
  | 'not_found'
  | 'paper_not_found'
  | 'invalid_state'
  | 'not_initialized'
  | 'scholar_key_missing'
  | 'unsupported_media_type'
  | 'rate_limited'
  | 'source_unavailable'
  | 'storage_unavailable'
  | 'source_rate_limited'
  | 'internal';
