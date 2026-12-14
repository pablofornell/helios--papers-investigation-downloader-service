import { readdir, readFile } from 'node:fs/promises';
import { gzipSync } from 'node:zlib';
import { expect, test, type Page } from '@playwright/test';
import { makePdf } from '../src/mock/pdf';
import { papers } from '../src/mock/data';

const FILE = 'Halloran 2026 - Reading Backwards [2611.04127v2].pdf';

// The real production build, with the real client, under the CSP of docs/api.md.
const DIST = 'node_modules/.cache/pids-e2e-dist';
const paper = papers[0]!;
const base = { wait_reason: null, error: null, speed_bps: 10, attempts: 1, sha256: null, verified: null, created_at: '2026-01-01T00:00:00Z', started_at: null, finished_at: null, path: null };
const running = { ...base, id: 'j1', paper: { ...papers[1]!, abstract: null }, state: 'running', total_bytes: 1000, done_bytes: 400 };
const done = { ...base, id: 'j2', paper: { ...paper, abstract: null }, state: 'done', total_bytes: 1000, done_bytes: 1000, verified: 'size', sha256: 'a'.repeat(64), path: `/mnt/papers/2026/${FILE}`, finished_at: '2026-01-02T00:00:00Z' };
const storage = { state: 'ok', path: '/mnt/papers', free_bytes: 5e11, total_bytes: 1e12, message: null };
const settings = { paper_path: '/mnt/papers', allowed_roots: ['/mnt'], scholar_key_set: false, scholar_key_source: null, scholar_searches_left: null, version: '9.9.9' };

async function backend(page: Page, signedIn: boolean) {
  const seen: { method: string; path: string; type: string | undefined; body: string | null }[] = [];
  const pdf = makePdf({ title: 'Under the policy', pages: 5 });
  await page.route('**/api/**', async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    const path = url.pathname.replace('/api', '');
    seen.push({ method: request.method(), path: path + url.search, type: request.headers()['content-type'], body: request.postData() });
    const json = (body: unknown, status = 200) => route.fulfill({ status, json: body as object });
    if (path === '/login') {
      signedIn = true;
      return route.fulfill({ status: 204 });
    }
    if (!signedIn) return json({ error: { code: 'unauthorized', message: 'x' } }, 401);
    if (path === '/events') {
      const send = (event: string, data: unknown) => `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`;
      return route.fulfill({
        contentType: 'text/event-stream',
        body: ': hello\n\n' + send('snapshot', { jobs: [running, done], storage, queue: { paused: false, next_start_at: null } }) + send('job', { ...running, done_bytes: 500 }) + 'event: job\ndata: not json\n\n',
      });
    }
    if (path === '/settings') return json(settings);
    if (path === '/storage') return json(storage);
    if (path === '/search') return json({ items: [papers[3]], total: 1, start: 0, next_start: null });
    if (path === '/jobs' && request.method() === 'POST') return json({ created: [{ ...running, id: 'j3', state: 'queued', paper: { ...papers[3]!, abstract: null } }], skipped: [] }, 201);
    if (path === '/jobs') return json({ jobs: [running, done] });
    if (path === '/jobs/j2') return json({ ...done, paper });
    if (path === '/jobs/j2/pdf') return route.fulfill({
        status: 200,
        // As the server sends it: shown in the page, with the name of the file.
        headers: { 'Content-Type': 'application/pdf', 'Content-Disposition': `inline; filename*=UTF-8''${encodeURIComponent(FILE)}` },
        body: Buffer.from(pdf),
      });
    return json({ error: { code: 'not_found', message: 'x' } }, 404);
  });
  return seen;
}

function watch(page: Page) {
  const problems: string[] = [];
  const outside: string[] = [];
  page.on('console', (message) => {
    if (/Content Security Policy|Refused to|MIME/i.test(message.text())) problems.push(message.text());
  });
  page.on('pageerror', (error) => problems.push(error.message));
  page.on('request', (request) => {
    if (!/^(?:blob|data):/.test(request.url()) && new URL(request.url()).hostname !== 'localhost') outside.push(request.url());
  });
  return { problems, outside };
}

test('works under the CSP with no outside requests', async ({ page }) => {
  const { problems, outside } = watch(page);
  const seen = await backend(page, false);
  await page.goto('/');
  await page.getByLabel('Password', { exact: true }).fill('secret');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Find a paper');
  await page.getByRole('textbox', { name: 'Search arXiv' }).fill('qubits');
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: /^Download Fewer Qubits/ }).click();
  await expect(page.getByTestId('announcer')).toContainText('Added to the queue');
  const nav = page.getByRole('navigation', { name: 'Main' }).first();
  await nav.getByRole('link', { name: /Downloads/ }).click();
  await expect(page.getByTestId('job-hero')).toContainText(/[45]0%/);
  await nav.getByRole('link', { name: 'Import' }).click();
  await nav.getByRole('link', { name: 'Library' }).click();
  await expect(page.getByTestId('library-row')).toHaveCount(1);
  await nav.getByRole('link', { name: 'Settings' }).click();
  await expect(page.getByText('Version 9.9.9')).toBeVisible();
  // Nothing of the reader was loaded until now.
  const loaded = await page.evaluate(() => performance.getEntriesByType('resource').map((one) => one.name));
  expect(loaded.filter((name) => /Reader|pdf/i.test(name))).toEqual([]);

  expect(problems).toEqual([]);
  expect(outside).toEqual([]);
  const writes = seen.filter((one) => one.method !== 'GET');
  expect(writes.map((one) => one.path)).toEqual(['/login', '/jobs']);
  for (const one of writes) expect(one.type).toBe('application/json');
  expect(JSON.parse(writes[1]!.body!)).toEqual({ items: [{ source: 'arxiv', id: '2610.18872v1' }] });
});

test('the reader works under the CSP, with its own worker and fonts', async ({ page }) => {
  const { problems, outside } = watch(page);
  await backend(page, true);
  await page.goto('/#/library/j2/read');
  await expect(page.locator('.textLayer span', { hasText: 'Under the policy' })).toBeAttached();
  await expect(page.getByTestId('page-count')).toHaveText('of 5');
  // Something was drawn: the first page has dark pixels.
  await expect
    .poll(() =>
      page.evaluate(() => {
        const canvas = document.querySelector<HTMLCanvasElement>('.page canvas');
        if (!canvas?.width) return 0;
        const data = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height / 3).data;
        let dark = 0;
        for (let i = 0; i < data.length; i += 4) if (data[i + 3]! > 100 && data[i]! < 100) dark += 1;
        return dark;
      }),
    )
    .toBeGreaterThan(500);
  await page.keyboard.press('Control+f');
  await page.getByPlaceholder('Find in this paper').fill('spectrum');
  await expect(page.getByTestId('matches')).toHaveText(/^1 of \d+$/);
  const loaded = await page.evaluate(() => performance.getEntriesByType('resource').map((one) => one.name));
  expect(loaded.some((name) => /Foxit|Liberation/.test(name))).toBe(true);
  expect(problems).toEqual([]);
  expect(outside).toEqual([]);
});

test('the PDF is saved with its own name, in the same window', async ({ page, context, browserName }) => {
  await backend(page, true);
  await page.goto('/#/library/j2');
  const link = page.getByRole('link', { name: 'Save PDF' });
  // The desktop app opens no new window to its own server.
  await expect(link).not.toHaveAttribute('target');
  const [file] = await Promise.all([page.waitForEvent('download'), link.click()]);
  // Playwright's WebKit reports the spaces of a name as underscores.
  expect(file.suggestedFilename()).toBe(browserName === 'webkit' ? FILE.replaceAll(' ', '_') : FILE);
  expect(context.pages()).toHaveLength(1);
  expect(page.url()).toContain('#/library/j2');
});

test('the build has no mock, and the first load is small', async () => {
  const html = await readFile(`${DIST}/index.html`, 'utf8');
  expect(html).not.toMatch(/<script(?![^>]*src=)/);
  const files = await readdir(`${DIST}/assets`);
  let all = '';
  for (const file of files.filter((name) => name.endsWith('.js') && !/worker/.test(name))) all += await readFile(`${DIST}/assets/${file}`, 'utf8');
  expect(all).not.toContain('__mock');
  expect(all).not.toContain('scenario');
  const first = [...html.matchAll(/(?:src|href)="\/(assets\/[^"]+\.(?:js|css))"/g)].map((match) => match[1]!);
  let size = 0;
  for (const file of first) size += gzipSync(await readFile(`${DIST}/${file}`)).length;
  expect(first.length).toBeGreaterThan(0);
  expect(size).toBeLessThan(130_000);
});
