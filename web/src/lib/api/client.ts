import { noteServerTime } from '../clock';
import type {
  ErrorCode,
  ImportResult,
  Job,
  JobAction,
  NewItem,
  Page,
  Paper,
  Queue,
  ScholarItem,
  Settings,
  Skipped,
  SortKey,
  Storage,
  StorageTest,
} from './types';

/** `offline`, `timeout` and `bad_response` are made by the client; the rest come from the server. */
export type ClientErrorCode = ErrorCode | 'offline' | 'timeout' | 'bad_response' | (string & {});

export class ApiError extends Error {
  constructor(
    readonly code: ClientErrorCode,
    message: string,
    readonly status = 0,
    /** Seconds from `Retry-After`, if the server sent it. */
    readonly retryAfter: number | null = null,
  ) {
    super(message);
    this.name = 'ApiError';
  }
}

let onUnauthorized: () => void = () => {};

/** The session store registers here, so every 401 leads to the login screen. */
export function setUnauthorizedHandler(handler: () => void): void {
  onUnauthorized = handler;
}

function retryAfterSeconds(response: Response): number | null {
  const raw = response.headers.get('Retry-After');
  if (!raw) return null;
  const seconds = Number(raw);
  if (Number.isFinite(seconds)) return Math.max(0, Math.ceil(seconds));
  const date = Date.parse(raw);
  return Number.isNaN(date) ? null : Math.max(0, Math.ceil((date - Date.now()) / 1000));
}

async function toError(response: Response): Promise<ApiError> {
  let code: ClientErrorCode = 'bad_response';
  let message = `HTTP ${response.status}`;
  try {
    const body = (await response.json()) as { error?: { code?: string; message?: string } };
    if (body.error?.code) code = body.error.code;
    if (body.error?.message) message = body.error.message;
  } catch {
    // A proxy can answer with HTML. Keep the generic error.
  }
  return new ApiError(code, message, response.status, retryAfterSeconds(response));
}

/** How long one request may take, in milliseconds. */
const LIMIT = {
  normal: 15_000,
  /** The server tests a folder. A network share can take its time. */
  storage: 60_000,
  /** The server asks arXiv or SerpApi. All requests share one turn, so one can wait for others. */
  source: 120_000,
} as const;

interface RequestOptions {
  body?: unknown;
  /** The caller gave up. This is an AbortError, not a failure. */
  signal?: AbortSignal;
  limit?: number;
  /** The answer is plain text, not JSON. */
  text?: boolean;
}

async function request<T>(
  method: 'GET' | 'POST' | 'PUT' | 'DELETE',
  path: string,
  options: RequestOptions = {},
): Promise<T> {
  const { signal, limit = LIMIT.normal } = options;
  const control = new AbortController();
  let late = false;
  const timer = setTimeout(() => {
    late = true;
    control.abort();
  }, limit);
  const giveUp = () => control.abort();
  if (signal?.aborted) giveUp();
  signal?.addEventListener('abort', giveUp, { once: true });
  try {
    // The limit also covers the body of the answer.
    return await send<T>(method, path, options.body, control.signal, options.text ?? false);
  } catch (cause) {
    if (late && !signal?.aborted) throw new ApiError('timeout', 'The server took too long to answer.');
    throw cause;
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener('abort', giveUp);
  }
}

async function send<T>(method: string, path: string, body: unknown, signal: AbortSignal, text: boolean): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
      credentials: 'same-origin',
      cache: 'no-store',
      signal,
      ...(method === 'GET'
        ? {}
        : {
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(body ?? {}),
          }),
    });
  } catch (cause) {
    if (cause instanceof DOMException && cause.name === 'AbortError') throw cause;
    throw new ApiError('offline', 'The server did not answer.');
  }
  noteServerTime(response.headers.get('Date'));
  if (!response.ok) {
    const error = await toError(response);
    if (response.status === 401 && error.code !== 'invalid_password') onUnauthorized();
    throw error;
  }
  if (response.status === 204) return undefined as T;
  try {
    if (text) return (await response.text()) as T;
    return (await response.json()) as T;
  } catch (cause) {
    if (cause instanceof DOMException && cause.name === 'AbortError') throw cause;
    throw new ApiError('bad_response', 'The answer is not valid JSON.', response.status);
  }
}

function query(params: Record<string, string | null | undefined>): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) if (value) search.set(key, value);
  const text = search.toString();
  return text ? `?${text}` : '';
}

export interface SearchQuery {
  q?: string;
  title?: string;
  author?: string;
  abstract?: string;
  /** Categories or whole archives with commas between them. */
  category?: string;
  from?: string;
  to?: string;
  sort?: SortKey;
  start?: number;
}

const id = encodeURIComponent;

export const api = {
  login: (password: string) => request<void>('POST', '/login', { body: { password } }),
  logout: () => request<void>('POST', '/logout'),

  search: ({ start, ...params }: SearchQuery, signal?: AbortSignal) =>
    request<Page<Paper>>('GET', `/search${query({ ...params, start: start ? String(start) : null })}`, { signal, limit: LIMIT.source }),
  paper: (ref: string, signal?: AbortSignal) =>
    request<Paper>('GET', `/paper${query({ id: ref })}`, { signal, limit: LIMIT.source }),
  match: (title: string, author: string | null, signal?: AbortSignal) =>
    request<{ paper: Paper | null }>('GET', `/match${query({ title, author })}`, { signal, limit: LIMIT.source }),
  scholar: (params: { q: string; from?: string; to?: string; start?: number }, signal?: AbortSignal) =>
    request<Page<ScholarItem>>(
      'GET',
      `/scholar${query({ ...params, start: params.start ? String(params.start) : null })}`,
      { signal, limit: LIMIT.source },
    ),
  saveScholarKey: (key: string) => request<Settings>('PUT', '/scholar/key', { body: { key }, limit: LIMIT.source }),
  removeScholarKey: () => request<Settings>('DELETE', '/scholar/key'),
  /** Reads the text. It makes no request to another site. */
  import: (text: string) => request<ImportResult>('POST', '/import', { body: { text } }),

  jobs: () => request<{ jobs: Job[] }>('GET', '/jobs'),
  job: (job: string, signal?: AbortSignal) => request<Job>('GET', `/jobs/${id(job)}`, { signal }),
  /** At most 100 items. */
  createJobs: (items: NewItem[]) =>
    request<{ created: Job[]; skipped: Skipped[] }>('POST', '/jobs', { body: { items }, limit: LIMIT.source }),
  jobAction: (job: string, action: JobAction) => request<Job>('POST', `/jobs/${id(job)}/${action}`),
  deleteJob: (job: string) => request<void>('DELETE', `/jobs/${id(job)}`),
  pdfUrl: (job: string) => `/api/jobs/${id(job)}/pdf`,
  bibtex: (jobs?: string[]) =>
    request<string>('GET', `/bibtex${jobs ? `?id=${jobs.map(id).join(',')}` : ''}`, { text: true, limit: LIMIT.storage }),
  queue: (action: 'pause' | 'resume') => request<Queue>('POST', `/queue/${action}`),

  settings: () => request<Settings>('GET', '/settings'),
  saveSettings: (paper_path: string) =>
    request<Settings>('PUT', '/settings', { body: { paper_path }, limit: LIMIT.storage }),
  storage: () => request<Storage>('GET', '/storage'),
  testStorage: (path: string) =>
    request<StorageTest>('POST', '/storage/test', { body: { path }, limit: LIMIT.storage }),
  initializeStorage: (path: string) =>
    request<StorageTest>('POST', '/storage/initialize', { body: { path }, limit: LIMIT.storage }),
};
