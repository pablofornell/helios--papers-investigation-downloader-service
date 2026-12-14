// The whole way with the real server and the real arXiv, in a browser. It is not part of `pnpm test`,
// because it needs the internet. Build the interface and then the server first, then:
//   node e2e/live.mjs ../target/release/pids-server [folder for screenshots]
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { chromium } from '@playwright/test';

const [binary, shots = 'test-results/live'] = process.argv.slice(2);
assert(binary, 'Give the path of the server binary.');
const home = mkdtempSync(join(tmpdir(), 'pids-live-'));
const papers = join(home, 'papers');
mkdirSync(papers);
mkdirSync(shots, { recursive: true });
const PORT = process.env.PIDS_LIVE_PORT ?? '18761';
const server = spawn(resolve(binary), {
  env: { ...process.env, PIDS_PASSWORD: 'live-test', PIDS_DATA_DIR: join(home, 'data'), PIDS_ALLOWED_ROOTS: home, PIDS_BIND: `127.0.0.1:${PORT}` },
  stdio: ['ignore', 'inherit', 'inherit'],
});
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
const page = await browser.newPage({ viewport: { width: 1280, height: 860 } });
const problems = [];
page.on('console', (m) => m.type() === 'error' && problems.push(m.text()));
page.on('pageerror', (e) => problems.push(String(e)));
const step = async (name) => {
  console.log(`ok: ${name}`);
  await page.screenshot({ path: join(shots, `${name}.png`) });
};
try {
  const base = `http://127.0.0.1:${PORT}`;
  for (let i = 0; ; i++) {
    if (await fetch(`${base}/api/health`).then((r) => r.ok, () => false)) break;
    assert(i < 50, 'the server does not answer');
    await new Promise((r) => setTimeout(r, 100));
  }
  await page.goto(base);
  await page.getByLabel('Password', { exact: true }).fill('live-test');
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => !document.querySelector('input[type=password]'));
  await step('1-logged-in');

  await page.goto(`${base}/#/settings`);
  await page.getByLabel('Folder path').fill(papers);
  await page.getByRole('button', { name: 'Test', exact: true }).click();
  await page.getByTestId('test-result').waitFor();
  await step('2-folder-tested');
  await page.getByRole('button', { name: 'Initialize', exact: true }).click();
  await page.getByRole('button', { name: 'Initialize folder', exact: true }).click();
  await page.getByRole('button', { name: 'Use this folder', exact: true }).click();
  await page.waitForFunction(() => fetch('/api/settings').then((r) => r.json()).then((s) => s.paper_path !== null));
  await step('3-folder-saved');

  await page.goto(`${base}/#/`);
  await page.getByRole('textbox', { name: /Search arXiv/ }).fill('"attention is all you need"');
  await page.keyboard.press('Enter');
  await page.getByText('Attention Is All You Need', { exact: true }).first().waitFor({ timeout: 120_000 });
  await step('4-results');

  await page.goto(`${base}/#/paper/1706.03762v7`);
  await page.getByRole('heading', { name: 'Attention Is All You Need' }).waitFor({ timeout: 120_000 });
  await step('5-paper');
  await page.getByRole('button', { name: /^Download/ }).first().click();
  const jobs = () => page.evaluate(() => fetch('/api/jobs').then((r) => r.json()).then((l) => l.jobs));
  let job;
  for (let i = 0; job?.state !== 'done'; i++) {
    assert(i < 120 && job?.state !== 'failed', `the download did not finish: ${JSON.stringify(job)}`);
    await page.waitForTimeout(1000);
    [job] = await jobs();
  }
  await page.goto(`${base}/#/library`);
  await page.getByText('Attention Is All You Need').first().waitFor();
  await step('6-library');

  await page.goto(`${base}/#/library/${job.id}/read`);
  await page.getByText('Provided proper attribution is provided').first().waitFor({ timeout: 60_000 });
  await step('7-reader');

  const year = readdirSync(join(papers, '2017')).sort();
  assert.equal(year.length, 3, year.join(', '));
  assert(readFileSync(join(papers, '2017', year.find((n) => n.endsWith('.pdf')))).subarray(0, 5).equals(Buffer.from('%PDF-')));
  console.log(year.join('\n'));
  // The session check before the login gives one 401 in the console.
  const real = problems.filter((p) => !p.includes('401'));
  assert.deepEqual(real, [], 'errors in the browser console');
  console.log('live test passed');
} catch (e) {
  await page.screenshot({ path: join(shots, 'failed.png') });
  console.error(problems.join('\n'));
  throw e;
} finally {
  await browser.close();
  server.kill();
  rmSync(home, { recursive: true, force: true });
}
