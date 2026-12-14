import { api, ApiError } from '../api/client';
import { connectEvents } from '../api/events';
import type { Job, JobAction, Paper, Queue, Storage } from '../api/types';
import { withoutFragment } from '../paperref';
import { stableKey } from '../signature';
import { explain, S } from '../strings';
import { tex } from '../tex';
import { href } from './router.svelte';
import { toasts } from './toasts.svelte';

/** Jobs, storage and the queue, kept current by the event stream. */
class Live {
  jobs = $state.raw<Job[]>([]);
  /** Finished papers, newest first. Progress events do not make a new list, so a large library stays still. */
  done = $state.raw<Job[]>([]);
  storage = $state.raw<Storage | null>(null);
  queue = $state.raw<Queue>({ paused: false, next_start_at: null });
  /** False until the first list of jobs arrived. */
  loaded = $state(false);
  error = $state.raw<ApiError | null>(null);
  connection = $state<'connecting' | 'live' | 'lost'>('connecting');
  /** The tab is hidden and gets no news, so fast numbers are not current. */
  asleep = $state(false);
  /** Ids with a request in flight. `queue` is the queue itself. */
  busy = $state.raw<ReadonlySet<string>>(new Set());

  #disconnect: (() => void) | null = null;
  #lostTimer: ReturnType<typeof setTimeout> | undefined;
  /** How many events arrived, in total and per job. See `#unseen`. */
  #events = 0;
  #jobEvents = new Map<string, number>();

  start(): void {
    if (this.#disconnect) return;
    this.#disconnect = connectEvents({
      onOpen: () => {
        this.#forgetLost();
        this.asleep = false;
        if (this.connection === 'lost') toasts.announce(S.connection.back);
        this.connection = 'live';
        this.error = null;
      },
      onLost: () => {
        // A short drop is normal after a server restart. Do not flash the banner.
        this.#lostTimer ??= setTimeout(() => {
          this.connection = 'lost';
        }, 1500);
      },
      onPause: () => {
        // Closed on purpose. This is not a lost connection.
        this.#forgetLost();
        this.connection = 'connecting';
        this.asleep = true;
      },
      probe: () => this.refresh(),
      onSnapshot: ({ jobs, storage, queue }) => {
        this.#count();
        this.#replace(jobs, storage);
        this.queue = queue;
      },
      onJob: (job) => {
        this.#count(job.id);
        this.#put([job]);
      },
      onJobRemoved: (id) => {
        this.#count(id);
        this.#drop(id);
      },
      onStorage: (storage) => {
        this.#count();
        this.storage = storage;
      },
      onQueue: (queue) => {
        this.#count('queue');
        this.queue = queue;
      },
    });
  }

  stop(): void {
    this.#disconnect?.();
    this.#disconnect = null;
    this.#forgetLost();
    this.asleep = false;
    this.jobs = [];
    this.done = [];
    this.storage = null;
    this.queue = { paused: false, next_start_at: null };
    this.loaded = false;
    this.error = null;
    this.connection = 'connecting';
    this.busy = new Set();
    this.#jobEvents.clear();
  }

  #forgetLost(): void {
    clearTimeout(this.#lostTimer);
    this.#lostTimer = undefined;
  }

  #count(id?: string): void {
    this.#events += 1;
    if (id) this.#jobEvents.set(id, (this.#jobEvents.get(id) ?? 0) + 1);
  }

  /**
   * Call before a request. The returned function says if the answer is still the newest news:
   * an event that arrived in between is newer, and the stream will also bring this change.
   */
  #unseen(id?: string): () => boolean {
    const now = () => (id ? (this.#jobEvents.get(id) ?? 0) : this.#events);
    const before = now();
    return () => now() === before;
  }

  /** Loads the same data without the stream. Returns false when the session is over. No route gives the queue. */
  async refresh(): Promise<boolean> {
    const current = this.#unseen();
    try {
      const [{ jobs }, storage] = await Promise.all([api.jobs(), api.storage()]);
      if (!this.#disconnect) return false;
      if (current()) this.#replace(jobs, storage);
      this.error = null;
      return true;
    } catch (error) {
      if (!(error instanceof ApiError)) throw error;
      if (error.status === 401) return false;
      this.error = error;
      return true;
    }
  }

  /* ---------------------------------------------------------- derived */

  running = $derived(this.jobs.find((job) => job.state === 'running') ?? null);
  /** Oldest first: the order in which the queue works. */
  queued = $derived(this.jobs.filter((job) => job.state === 'queued').reverse());
  failed = $derived(this.jobs.filter((job) => job.state === 'failed'));
  cancelled = $derived(this.jobs.filter((job) => job.state === 'cancelled'));
  active = $derived((this.running ? 1 : 0) + this.queued.length);
  ready = $derived(this.storage?.state !== 'not_configured');

  /** The newest job of each version, of each paper with all its versions, and of each link. A cancelled job does not count. */
  #byPaper = $derived.by(() => {
    const map = new Map<string, Job>();
    for (const job of this.jobs) {
      if (job.state === 'cancelled') continue;
      for (const key of [job.paper.key, stableKey(job.paper.key), job.paper.pdf_url]) if (key && !map.has(key)) map.set(key, job);
    }
    return map;
  });

  /** The job of this version of a paper, or else of another version. */
  jobOf(paper: Pick<Paper, 'key' | 'pdf_url'>): Job | null {
    return this.#byPaper.get(paper.key) ?? this.#byPaper.get(stableKey(paper.key)) ?? this.jobOfPdf(paper.pdf_url);
  }
  jobOfArxiv(ref: string): Job | null {
    return this.#byPaper.get(`arxiv:${ref}`) ?? this.#byPaper.get(stableKey(`arxiv:${ref}`)) ?? null;
  }
  jobOfPdf(url: string): Job | null {
    return this.#byPaper.get(withoutFragment(url)) ?? null;
  }
  byId(id: string): Job | null {
    return this.jobs.find((job) => job.id === id) ?? null;
  }

  /* ---------------------------------------------------------- actions */

  /** Jobs that this page has just created. The stream may have brought them first. */
  add(jobs: Job[]): void {
    this.#put(jobs.filter((job) => !this.#jobEvents.has(job.id)));
  }

  async act(job: Job, action: JobAction): Promise<boolean> {
    return this.#run(job.id, async () => {
      const current = this.#unseen(job.id);
      const next = await api.jobAction(job.id, action);
      if (current()) this.#put([next]);
    });
  }

  async remove(job: Job): Promise<boolean> {
    return this.#run(job.id, async () => {
      try {
        await api.deleteJob(job.id);
      } catch (error) {
        // Someone else removed it. The result is what the user wanted.
        if (!(error instanceof ApiError && error.code === 'not_found')) throw error;
      }
      this.#drop(job.id);
    });
  }

  /** One after another, and it stops at the first problem. Returns how many worked. */
  async each(jobs: Job[], action: JobAction | 'remove'): Promise<number> {
    let worked = 0;
    for (const job of jobs) {
      const ok = action === 'remove' ? await this.remove(job) : await this.act(job, action);
      if (!ok) break;
      worked += 1;
    }
    return worked;
  }

  async setPaused(paused: boolean): Promise<void> {
    await this.#run('queue', async () => {
      const current = this.#unseen('queue');
      const queue = await api.queue(paused ? 'pause' : 'resume');
      if (current()) this.queue = queue;
    });
  }

  async #run(id: string, task: () => Promise<void>): Promise<boolean> {
    if (this.busy.has(id)) return false;
    this.busy = new Set([...this.busy, id]);
    try {
      await task();
      return true;
    } catch (error) {
      if (!(error instanceof ApiError)) throw error;
      if (error.code === 'unauthorized') return false; // The login screen explains it.
      const { title, text } = explain(error.code);
      toasts.show({ kind: 'error', title, text });
      // The list here may be behind the server.
      if (error.code === 'invalid_state' || error.code === 'not_found') void this.refresh();
      return false;
    } finally {
      this.busy = new Set([...this.busy].filter((other) => other !== id));
    }
  }

  /* ---------------------------------------------------------- updates */

  #replace(jobs: Job[], storage: Storage): void {
    const known = new Map(this.jobs.map((job) => [job.id, job]));
    const wasLoaded = this.loaded;
    this.jobs = [...jobs].sort(newestFirst);
    this.storage = storage;
    this.loaded = true;
    this.#sortDone();
    if (wasLoaded) for (const job of this.jobs) this.#announce(known.get(job.id), job);
  }

  #put(jobs: Job[]): void {
    if (!jobs.length) return;
    const list = [...this.jobs];
    let added = false;
    let finished = false;
    for (const job of jobs) {
      const index = list.findIndex((other) => other.id === job.id);
      const before = index < 0 ? undefined : list[index];
      // The detail of a job has the abstract, a list has not.
      const next = job.paper.abstract ? { ...job, paper: { ...job.paper, abstract: null } } : job;
      if (index < 0) {
        list.unshift(next);
        added = true;
      } else list[index] = next;
      finished ||= job.state === 'done' || before?.state === 'done';
      this.#announce(before, job);
    }
    this.jobs = added ? list.sort(newestFirst) : list;
    if (finished) this.#sortDone();
  }

  #drop(id: string): void {
    const gone = this.byId(id);
    this.jobs = this.jobs.filter((job) => job.id !== id);
    if (gone?.state === 'done') this.#sortDone();
  }

  #sortDone(): void {
    this.done = this.jobs
      .filter((job) => job.state === 'done')
      .sort((a, b) => compare(b.finished_at ?? '', a.finished_at ?? ''));
  }

  #announce(before: Job | undefined, job: Job): void {
    if (!before || before.state === job.state) return;
    const title = tex(job.paper.title);
    if (job.state === 'done') {
      // One toast for each of many small papers would cover the page. The last one is enough.
      toasts.replace('done', {
        kind: 'ok',
        title: S.downloads.toastDone,
        text: title,
        action: { label: S.paper.read, href: href.read(job.id) },
      });
      toasts.announce(S.downloads.announceDone(title));
    } else if (job.state === 'failed') {
      toasts.replace('failed', {
        kind: 'error',
        title: S.downloads.toastFailed,
        text: title,
        action: { label: S.downloads.toJob, href: href.downloads(job.id) },
      });
      toasts.announce(S.downloads.announceFailed(title));
    }
  }
}

/** The times are RFC 3339 in UTC, so their text has the right order. This is much faster than `localeCompare`. */
const compare = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);
const newestFirst = (a: Job, b: Job): number => compare(b.created_at, a.created_at);

export const live = new Live();
