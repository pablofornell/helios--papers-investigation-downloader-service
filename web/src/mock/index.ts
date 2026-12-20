// Dev-only backend. Choose a scenario with ?scenario=NAME; add &freeze=1 to stop the simulation.
import type { ImportEntry, Job, NewItem, Paper, Queue, Settings, Skipped, Storage, StorageTest, WaitReason } from '../lib/api/types';
import { bibtexOf, joinBibtex } from '../lib/bibtex';
import { parseInput, withoutFragment } from '../lib/paperref';
import { ago, makeJob, manyPapers, papers, scholarItems, web } from './data';
import { makePdf } from './pdf';

const TB = 1e12;

export function installMock(): void {
  const url = new URLSearchParams(location.search);
  const scenario = url.get('scenario') ?? 'default';
  const frozen = url.get('freeze') === '1';
  const is = (...names: string[]) => names.includes(scenario);

  /* ------------------------------------------------------------ state */

  let signedIn = !is('login', 'login-limited', 'login-down') || sessionStorage.getItem('mock.in') === '1';
  let networkDown = is('login-down', 'offline');
  const fresh = is('first-run', 'local-fs');
  const keyed = !is('no-key', 'first-run');
  const settings: Settings = {
    paper_path: fresh ? null : '/mnt/papers',
    allowed_roots: ['/mnt', '/srv/nfs'],
    scholar_key_set: keyed,
    scholar_key_source: !keyed ? null : is('env-key') ? 'env' : 'ui',
    scholar_searches_left: keyed ? 93 : null,
    version: '0.1.0',
  };
  const initialized = new Set(fresh ? [] : ['/mnt/papers']);
  const storage: Storage = { state: 'ok', path: '/mnt/papers', free_bytes: 1.24 * TB, total_bytes: 4 * TB, message: null };
  const breakStorage = (state: Storage['state'], message: string | null) => Object.assign(storage, { state, message, free_bytes: null, total_bytes: null });
  if (fresh) {
    breakStorage('not_configured', null);
    storage.path = null;
  }
  if (is('not-initialized')) breakStorage('not_initialized', 'The marker file .pids-root is missing.');
  if (is('unavailable', 'waiting-storage')) breakStorage('unavailable', 'stat /mnt/papers: Stale file handle (os error 116)');

  const queue: Queue = { paused: is('paused', 'paused-empty'), next_start_at: null };
  const courtesy = () => (queue.next_start_at = new Date(Date.now() + 12_400).toISOString());

  let jobs: Job[] = [];
  const paper = (id: string) => papers.find((one) => one.arxiv_id === id)!;
  const done = (one: Paper, minutes: number) => makeJob(one, { state: 'done', created_at: ago(minutes + 2), started_at: ago(minutes + 1), finished_at: ago(minutes) });
  const library = () => [done(paper('2610.18872'), 35), done(web, 70), done(paper('1706.03762'), 1500), done(paper('cond-mat/0011267'), 4400), done(paper('2609.10244'), 9000)];
  const running = (patch: Partial<Job> & { progress?: number } = {}) =>
    makeJob(paper('2611.01893'), { state: 'running', progress: 0.62, total_bytes: 8_430_112, speed_bps: 1_840_000, started_at: ago(0.1), created_at: ago(7), ...patch });
  const waiting = () => [makeJob(paper('2608.21005'), { created_at: ago(1) }), makeJob(paper('2609.17736'), { created_at: ago(2) }), makeJob(paper('2605.11902'), { created_at: ago(3) })];
  const broken = (one: Paper, code: string, message: string, minutes: number) => makeJob(one, { state: 'failed', attempts: 3, created_at: ago(minutes), finished_at: ago(minutes - 2), error: { code, message } });

  if (is('empty', 'paused-empty') || fresh) jobs = [];
  else if (is('large')) jobs = manyPapers(2000).map((one, i) => done(one, 20 + i * 170));
  else if (is('library-only', 'pdf-gone', 'pdf-broken', 'pdf-slow')) jobs = library();
  else if (is('busy')) jobs = [...manyPapers(120).map((one, i) => makeJob(one, { created_at: ago(1 + i / 100) })), running(), ...library()];
  else if (is('courtesy')) {
    jobs = [...waiting(), ...library()];
    courtesy();
  } else if (is('paused')) jobs = [...waiting(), ...library()];
  else if (is('waiting-storage', 'waiting-source', 'waiting-network')) {
    const reason: WaitReason = is('waiting-storage') ? 'storage_unavailable' : is('waiting-source') ? 'source_rate_limited' : 'network_retry';
    jobs = [...waiting(), running({ wait_reason: reason, speed_bps: 0, progress: 0.2 }), ...library()];
  } else if (is('problems')) {
    jobs = [
      ...waiting().filter((job) => job.paper.arxiv_id !== '2609.17736'),
      running({ progress: 0.3 }),
      broken({ ...web, key: 'web:aa', pdf_url: 'https://publisher.example.com/a.pdf', title: 'Light Sails in Practice', year: 2022 }, 'not_a_pdf', 'The answer starts with "<!DOCTYPE html>".', 30),
      broken(paper('2607.15520'), 'paper_not_found', 'arXiv answered 404 for 2607.15520v1.', 50),
      broken(paper('2606.08811'), 'incomplete', 'Got 1200331 of 2400012 bytes.', 80),
      broken(paper('2609.17736'), 'storage_unavailable', 'stat /mnt/old: No such file or directory (os error 2)', 85),
      makeJob(paper('2604.02087'), { state: 'cancelled', created_at: ago(90), finished_at: ago(89) }),
      ...library(),
    ];
  } else if (is('many-problems')) {
    jobs = manyPapers(250).map((one, i) =>
      i < 120 ? broken(one, 'source_unavailable', 'arXiv answered with status 502.', 10 + i) : makeJob(one, { state: 'cancelled', created_at: ago(10 + i), finished_at: ago(9 + i) }),
    );
  } else jobs = [...waiting(), running(), broken(paper('2607.15520'), 'paper_not_found', 'arXiv answered 404 for 2607.15520v1.', 50), ...library()];

  /* ----------------------------------------------------------- stream */

  const streams = new Set<MockEventSource>();
  let opened = 0;

  class MockEventSource extends EventTarget {
    static readonly CONNECTING = 0;
    static readonly OPEN = 1;
    static readonly CLOSED = 2;
    readyState = 0;
    onopen: (() => void) | null = null;
    onerror: (() => void) | null = null;
    onmessage = null;

    constructor(readonly url: string) {
      super();
      opened += 1;
      setTimeout(() => this.#connect(), 30);
    }
    #connect(): void {
      if (this.readyState === 2 || is('slow')) return;
      if (networkDown || !signedIn) {
        this.readyState = 2;
        this.onerror?.();
        return;
      }
      this.readyState = 1;
      streams.add(this);
      this.onopen?.();
      this.send('snapshot', { jobs, storage, queue });
    }
    send(name: string, data: unknown): void {
      if (this.readyState === 1) this.dispatchEvent(new MessageEvent(name, { data: JSON.stringify(data) }));
    }
    drop(): void {
      streams.delete(this);
      this.readyState = 2;
      this.onerror?.();
    }
    close(): void {
      this.readyState = 2;
      streams.delete(this);
    }
  }

  const broadcast = (name: string, data: unknown) => streams.forEach((stream) => stream.send(name, data));
  const changed = (job: Job) => broadcast('job', job);

  /* ------------------------------------------------------- simulation */

  const STEP = 0.5;
  function tick(): void {
    if (storage.state !== 'ok') return;
    let job = jobs.find((other) => other.state === 'running');
    if (!job) {
      job = jobs.findLast((other) => other.state === 'queued');
      if (!job || queue.paused || (queue.next_start_at && Date.parse(queue.next_start_at) > Date.now())) return;
      queue.next_start_at = null;
      broadcast('queue', queue);
      Object.assign(job, { state: 'running', started_at: new Date().toISOString(), attempts: job.attempts + 1, total_bytes: 3_200_000 });
    }
    if (job.wait_reason) return;
    job.speed_bps = Math.round(1.9e6 + Math.sin(Date.now() / 900) * 4e5);
    job.done_bytes = Math.min(job.total_bytes!, job.done_bytes + job.speed_bps * STEP);
    if (job.done_bytes >= job.total_bytes!) finish(job);
    changed(job);
  }
  function finish(job: Job): void {
    const { path, sha256, verified } = makeJob(job.paper, { state: 'done' });
    Object.assign(job, { state: 'done', path, sha256, verified, speed_bps: 0, wait_reason: null, done_bytes: job.total_bytes, finished_at: new Date().toISOString() });
    if (jobs.some((other) => other.state === 'queued')) courtesy();
    broadcast('queue', queue);
  }
  if (!frozen) setInterval(tick, STEP * 1000);
  setInterval(() => broadcast('ping', {}), 15_000);
  if (is('lost')) {
    setTimeout(() => {
      networkDown = true;
      streams.forEach((stream) => stream.drop());
    }, 600);
  }
  if (is('expired')) setTimeout(() => (signedIn = false), 600);

  /* ---------------------------------------------------------- requests */

  const json = (body: unknown, status = 200, headers: Record<string, string> = {}) =>
    new Response(body === undefined ? null : JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json', ...headers } });
  const fail = (status: number, code: string, message: string, headers?: Record<string, string>) => json({ error: { code, message } }, status, headers);
  const gone = () => json(undefined, 204);

  function testPath(path: string): StorageTest {
    const local = is('local-fs') || path.includes('local');
    const missing = path.includes('missing');
    const readonly = path.includes('readonly');
    return {
      path,
      exists: !missing,
      writable: !missing && !readonly,
      initialized: initialized.has(path),
      filesystem: missing ? null : local ? 'ext4' : 'nfs4',
      is_network: !missing && !local,
      free_bytes: missing ? null : local ? 42e9 : 1.24 * TB,
      total_bytes: missing ? null : local ? 240e9 : 4 * TB,
      message: missing ? 'No such file or directory (os error 2)' : readonly ? 'Write test failed: Permission denied (os error 13)' : null,
    };
  }
  function pathProblem(path: string): Response | null {
    if (!path.startsWith('/')) return fail(400, 'invalid_path', 'The path must be absolute.');
    if (!settings.allowed_roots.some((root) => path === root || path.startsWith(`${root}/`))) return fail(400, 'path_not_allowed', 'The path is outside the allowed roots.');
    return null;
  }

  const all = [...papers, ...manyPapers(160)];
  const sourceProblem = (): Response | null =>
    is('source-down') ? fail(502, 'source_unavailable', 'error sending request for url (export.arxiv.org)')
    : is('source-limited') ? fail(503, 'source_rate_limited', 'arXiv answered 503.', { 'Retry-After': '30' })
    : null;
  /** The newest version, or an older one that the id names. */
  function known(ref: string): Paper | undefined {
    const [, id, version] = /^(.*?)(?:v(\d+))?$/.exec(ref)!;
    const one = all.find((other) => other.arxiv_id === id);
    const v = version ? Number(version) : one?.version;
    if (!one || !v || v > one.version!) return undefined;
    return v === one.version ? one : { ...one, version: v, key: `arxiv:${id}v${v}`, page_url: `https://arxiv.org/abs/${id}v${v}`, pdf_url: `https://arxiv.org/pdf/${id}v${v}` };
  }
  /** Not SHA-256 as on the server, but also made from the link alone. */
  function webKey(url: string): string {
    const part = (seed: number) => [...url].reduce((h, c) => Math.imul(h ^ c.charCodeAt(0), 16777619) >>> 0, seed).toString(16).padStart(8, '0');
    return `web:${part(2166136261)}${part(40389)}`;
  }
  const plain = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();

  function search(params: URLSearchParams): Response {
    const problem = sourceProblem();
    if (problem) return problem;
    const texts: [string, (one: Paper) => string][] = [
      ['q', (one) => [one.title, one.abstract, ...one.authors, ...one.categories].join(' ')],
      ['title', (one) => one.title],
      ['author', (one) => one.authors.join(' ')],
      ['abstract', (one) => one.abstract ?? ''],
    ];
    const wanted = (params.get('category') ?? '').split(',').filter(Boolean);
    const found = all.filter(
      (one) =>
        texts.every(([name, of]) => plain(params.get(name) ?? '').split(' ').every((word) => plain(of(one)).includes(word))) &&
        (!wanted.length || one.categories.some((category) => wanted.some((want) => category === want || category.startsWith(`${want}.`)))) &&
        (!params.get('from') || one.year! >= Number(params.get('from'))) &&
        (!params.get('to') || one.year! <= Number(params.get('to'))),
    );
    if (params.get('sort') && params.get('sort') !== 'relevance') found.sort((a, b) => b.published!.localeCompare(a.published!));
    const start = Number(params.get('start') ?? 0);
    const items = is('search-empty') ? [] : found.slice(start, start + 25);
    return json({ items, total: is('search-empty') ? 0 : found.length, start, next_start: start + 25 < found.length && items.length ? start + 25 : null });
  }

  function readImport(text: string): Response {
    const entries: ImportEntry[] = [];
    let ignored = 0;
    const rest = text.replace(/@\w+\s*\{\s*([^,\s]+)\s*,([\s\S]*?)\n\s*\}/g, (_, key: string, body: string) => {
      const field = (name: string) => new RegExp(`\\b${name}\\s*=\\s*(?:\\{((?:[^{}]|\\{[^{}]*\\})*)\\}|"([^"]*)")`, 'i').exec(body)?.slice(1).find(Boolean)?.replace(/[{}]/g, '').trim() ?? null;
      const link = field('url');
      const ref = parseInput(field('eprint') ?? link ?? '');
      entries.push({
        title: field('title'),
        authors: field('author')?.split(' and ') ?? [],
        year: Number(field('year')) || null,
        doi: field('doi'),
        arxiv_id: ref.kind === 'arxiv' ? ref.ref : null,
        page_url: ref.kind === 'text' ? link : null,
        pdf_url: ref.kind === 'pdf' ? ref.url : null,
        input: key,
      });
      return '\n';
    });
    for (const line of rest.split('\n').map((one) => one.trim()).filter(Boolean)) {
      const ref = parseInput(line);
      if (ref.kind === 'text') ignored += 1;
      else entries.push({ title: null, authors: [], year: null, doi: null, arxiv_id: ref.kind === 'arxiv' ? ref.ref : null, page_url: null, pdf_url: ref.kind === 'pdf' ? ref.url : null, input: line });
    }
    if (entries.length > 200) return fail(400, 'invalid_request', 'The text has more than 200 entries.');
    return entries.length ? json({ entries, ignored }) : fail(400, 'invalid_request', 'No paper was found in the text.');
  }

  /** One job for each key. The version is a part of the key, so two versions are two papers. */
  const taken = (key: string) => jobs.find((job) => job.state !== 'cancelled' && job.paper.key === key);

  function create(items: NewItem[]): Response {
    if (items.length < 1 || items.length > 100) return fail(400, 'invalid_request', 'Give 1 to 100 items at once.');
    if (storage.state === 'not_configured') return fail(409, 'not_initialized', 'No paper folder is configured.');
    const problem = sourceProblem();
    if (problem) return problem;
    const created: Job[] = [];
    const skipped: Skipped[] = [];
    items.forEach((item, index) => {
      let one: Paper | undefined;
      const link = item.source === 'web' ? parseInput(item.pdf_url) : null;
      const ref = item.source === 'arxiv' ? item.id : link?.kind === 'arxiv' ? link.ref : null;
      if (ref) {
        one = known(ref);
        if (!one) return void skipped.push({ index, code: 'paper_not_found', message: 'arXiv does not know this paper or this version of it.', job_id: null });
      } else if (item.source === 'web') {
        const pdf = withoutFragment(item.pdf_url);
        one = { ...web, key: webKey(pdf), pdf_url: pdf, title: item.title, authors: item.authors, year: item.year, doi: item.doi, page_url: item.page_url };
      }
      const before = taken(one!.key);
      if (before) return void skipped.push({ index, code: 'duplicate_job', message: 'This paper has a job already.', job_id: before.id });
      const job = makeJob(one!, { created_at: new Date(Date.now() + index).toISOString() });
      jobs.unshift(job);
      created.push(job);
    });
    created.forEach(changed);
    return json({ created, skipped }, 201);
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  function route(method: string, path: string, params: URLSearchParams, body: any): Response {
    if (path === '/login') {
      if (is('login-limited')) return fail(429, 'rate_limited', 'Too many tries.', { 'Retry-After': '42' });
      if (body.password !== 'catalogue') return fail(401, 'invalid_password', 'Wrong password.');
      signedIn = true;
      sessionStorage.setItem('mock.in', '1');
      return gone();
    }
    if (!signedIn) return fail(401, 'unauthorized', 'Sign in first.');
    if (path === '/logout') {
      signedIn = false;
      sessionStorage.removeItem('mock.in');
      return gone();
    }
    if (path === '/search') return search(params);
    if (path === '/paper') {
      const problem = sourceProblem();
      if (problem) return problem;
      const one = known(params.get('id') ?? '');
      return one ? json(one) : fail(404, 'paper_not_found', 'arXiv does not know this id.');
    }
    if (path === '/match') {
      const title = params.get('title') ?? '';
      if ([...title].length > 300) return fail(400, 'invalid_request', 'title has more than 300 characters.');
      if (!plain(title)) return fail(400, 'invalid_request', 'title has no word.');
      return sourceProblem() ?? json({ paper: all.find((one) => plain(one.title) === plain(title)) ?? null });
    }
    if (path === '/scholar') {
      if (!settings.scholar_key_set) return fail(409, 'scholar_key_missing', 'There is no SerpApi key.');
      if (is('source-down')) return fail(502, 'source_unavailable', 'SerpApi did not answer.');
      const start = Number(params.get('start') ?? 0);
      settings.scholar_searches_left! -= 1;
      const items = is('search-empty') ? [] : scholarItems.map((item) => (start ? { ...item, title: `${item.title} (${start})`, arxiv_id: null } : item));
      return json({ items, total: items.length ? 1240 : 0, start, next_start: items.length && start < 20 ? start + 10 : null });
    }
    if (path === '/scholar/key') {
      if (method === 'DELETE') Object.assign(settings, { scholar_key_set: false, scholar_key_source: null, scholar_searches_left: null });
      else if (String(body.key).includes('bad')) return fail(400, 'invalid_key', 'Invalid API key.');
      else Object.assign(settings, { scholar_key_set: true, scholar_key_source: 'ui', scholar_searches_left: 250 });
      return json(settings);
    }
    if (path === '/import') return readImport(String(body.text ?? ''));
    if (path === '/jobs') return method === 'POST' ? create(body.items) : json({ jobs });
    if (path === '/bibtex') {
      const ids = params.get('id')?.split(',');
      const list = jobs.filter((job) => (ids ? ids.includes(job.id) : job.state === 'done')).reverse();
      return new Response(joinBibtex(list.map((job) => bibtexOf(job.paper))), { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
    }
    if (path === '/queue/pause' || path === '/queue/resume') {
      queue.paused = path.endsWith('pause');
      broadcast('queue', queue);
      return json(queue);
    }
    if (path === '/settings') {
      if (method === 'PUT') {
        const problem = pathProblem(body.paper_path);
        if (problem) return problem;
        if (!initialized.has(body.paper_path)) return fail(409, 'not_initialized', 'The marker file is missing.');
        settings.paper_path = body.paper_path;
        const { free_bytes, total_bytes } = testPath(body.paper_path);
        Object.assign(storage, { state: 'ok', path: body.paper_path, free_bytes, total_bytes, message: null });
        broadcast('storage', storage);
      }
      return json(settings);
    }
    if (path === '/storage') return json(storage);
    if (path === '/storage/test' || path === '/storage/initialize') {
      const problem = pathProblem(body.path);
      if (problem) return problem;
      if (path.endsWith('initialize')) initialized.add(body.path);
      return json(testPath(body.path));
    }

    const match = /^\/jobs\/([^/]+)(?:\/(\w+))?$/.exec(path);
    const job = match && jobs.find((other) => other.id === match[1]);
    if (!job) return fail(404, 'not_found', 'No such entry.');
    const action = match[2];
    if (!action && method === 'DELETE') {
      if (job.state === 'queued' || job.state === 'running') return fail(409, 'invalid_state', 'The job is not finished.');
      jobs = jobs.filter((other) => other !== job);
      broadcast('job_removed', { id: job.id });
      return gone();
    }
    if (!action) {
      const one = all.find((other) => other.arxiv_id !== null && other.arxiv_id === job.paper.arxiv_id);
      return json({ ...job, paper: { ...job.paper, abstract: one?.abstract ?? null } });
    }
    if (action === 'pdf') {
      if (job.state !== 'done' || is('pdf-gone')) return fail(404, 'not_found', 'The file is not there.');
      const { title, authors } = job.paper;
      const bytes = is('pdf-broken') ? new TextEncoder().encode('%PDF-1.5\nnothing more') : makePdf({ title: title.replace(/[$\\{}]/g, ''), authors: authors.slice(0, 4).join(', '), pages: 12 });
      return new Response(bytes, { headers: { 'Content-Type': 'application/pdf', 'Content-Length': String(bytes.length) } });
    }
    if (action === 'retry' && job.state === 'cancelled' && taken(job.paper.key)) return fail(409, 'invalid_state', 'Another job has the same paper.');
    if (action === 'cancel' && (job.state === 'queued' || job.state === 'running')) Object.assign(job, { state: 'cancelled', speed_bps: 0, wait_reason: null, finished_at: new Date().toISOString() });
    else if (action === 'retry' && (job.state === 'failed' || job.state === 'cancelled')) Object.assign(job, { state: 'queued', error: null, done_bytes: 0, total_bytes: null, finished_at: null });
    else return fail(409, 'invalid_state', 'The state of the job has changed.');
    changed(job);
    return json(job);
  }

  /* ---------------------------------------------------------- patches */

  const held = new Map<string, (() => void)[]>();
  const failing = new Map<string, number>();
  const SLOW = /^\/(?:search|paper|match|scholar|jobs.*|storage)$/;
  const realFetch = window.fetch.bind(window);
  window.fetch = async (input, init) => {
    const target = new URL(input instanceof Request ? input.url : String(input), location.href);
    if (!target.pathname.startsWith('/api/')) return realFetch(input, init);
    const path = target.pathname.slice(4);
    const method = init?.method ?? 'GET';
    const stuck = (is('slow') && SLOW.test(path)) || (is('pdf-slow') && path.endsWith('/pdf'));
    await new Promise<void>((resolve, reject) => {
      const timer = stuck ? undefined : setTimeout(resolve, path === '/match' ? 350 : 50 + Math.random() * 60);
      init?.signal?.addEventListener('abort', () => {
        clearTimeout(timer);
        reject(new DOMException('Aborted', 'AbortError'));
      });
    });
    if (networkDown) throw new TypeError('Failed to fetch');
    const body = init?.body ? JSON.parse(String(init.body)) : null;
    world.requests.push({ method, path, ...(target.search ? { query: target.search } : {}), body });
    const left = failing.get(`${method} ${path}`);
    if (left !== undefined) {
      if (left > 0) failing.set(`${method} ${path}`, left - 1);
      else failing.delete(`${method} ${path}`);
    }
    const answer = left === 0 ? fail(502, 'source_unavailable', 'arXiv answered with status 502.') : route(method, path, target.searchParams, body ?? {});
    const waiting = held.get(`${method} ${path}`);
    if (waiting) await new Promise<void>((resolve) => waiting.push(resolve));
    return answer;
  };
  window.EventSource = MockEventSource as unknown as typeof EventSource;

  // For tests: change the world from the outside.
  const world = {
    restore: () => void (networkDown = false),
    drop() {
      networkDown = true;
      streams.forEach((stream) => stream.drop());
    },
    /** `id` is the arXiv id, or the job id. */
    change(id: string, patch: Partial<Job>) {
      const job = jobs.find((other) => other.paper.arxiv_id === id || other.id === id)!;
      if (patch.state === 'done') finish(job);
      Object.assign(job, patch);
      changed(job);
    },
    idOf: (arxivId: string | null) => jobs.find((other) => other.paper.arxiv_id === arxivId)?.id,
    hold: (request: string) => void held.set(request, []),
    release(request: string) {
      held.get(request)?.forEach((arrive) => arrive());
      held.delete(request);
    },
    /** One answer fails, after so many good ones: `fail('POST /jobs', 1)` is the second. */
    fail: (request: string, after = 0) => void failing.set(request, after),
    streams: () => ({ open: streams.size, opened }),
    requests: [] as { method: string; path: string; query?: string; body: unknown }[],
  };
  Object.assign(window, { __mock: world });
}
