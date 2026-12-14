// Takes screenshots of every screen. Usage: node e2e/shots.mjs [OUT_DIR] [NAME_FILTER]
// WIDTHS=360,1280 THEMES=light FULL=1 choose the widths, the themes and whole pages.
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import { createServer } from 'vite';

const [out = 'test-results/shots', only = ''] = process.argv.slice(2);
process.env.VITE_MOCK = '1';
const server = await createServer({ root: fileURLToPath(new URL('..', import.meta.url)), server: { port: 5190, strictPort: true }, logLevel: 'error' });
await server.listen();
const base = 'http://localhost:5190';
const click = (name) => (page) => page.getByRole('button', { name }).first().click();
const test = async (page, path) => {
  await page.getByLabel('Folder path').fill(path);
  await page.getByRole('button', { name: 'Test', exact: true }).click();
  await page.getByTestId('test-result').waitFor();
};
const LIST = `@article{zielinski2026, title = {Fewer Qubits for the Same Surface Code}, author = {Zieliński, Tomasz and Raman, Priya}, year = {2026}
}
@article{unknown1999, title = {A Title that arXiv does not have}, author = {Nobody, Nora}, year = {1999}
}
@article{haddad2026, title = {Entropy Without Horizons}, author = {Haddad, Noor}, eprint = {2609.10244}, year = {2026}
}
2611.04127
https://physics.example.org/a/21.pdf
not a paper`;
const importList = async (page) => {
  await page.getByLabel('BibTeX, arXiv ids or links').fill(LIST);
  await page.getByRole('button', { name: 'Read the list' }).click();
  await page.getByTestId('import-row').first().waitFor();
};
const read = (then) => async (page) => {
  const id = await page.evaluate(() => window.__mock.idOf('1706.03762'));
  await page.evaluate((id) => { location.hash = `#/library/${id}/read`; }, id);
  await page.locator('.page canvas').first().waitFor({ timeout: 20_000 });
  await page.waitForTimeout(900);
  await then?.(page);
};
const recents = JSON.stringify([
  { target: '#/?q=dwarf+stars&category=astro-ph', label: 'dwarf stars · Astrophysics' },
  { target: '#/?author=%22Mira+Halloran%22&sort=submitted', label: 'Author: "Mira Halloran"' },
  { target: '#/?source=scholar&q=sodium+lines', label: 'sodium lines · Google Scholar' },
]);

const screens = [
  ['login', 'login', ''],
  ['login-error', 'login', '', async (page) => { await page.getByLabel('Password', { exact: true }).fill('x'); await page.keyboard.press('Enter'); await page.getByText('not correct').waitFor(); }],
  ['unreachable', 'offline', ''],
  ['discover', 'default', '#/'],
  ['discover-first-run', 'first-run', '#/'],
  ['discover-results', 'default', '#/?q=the'],
  ['discover-selected', 'empty', '#/?category=cs.LG,stat.ML&from=2020&sort=submitted', async (page) => { await page.getByRole('checkbox').nth(0).check(); await page.getByRole('checkbox').nth(2).check(); await page.getByRole('button', { name: /Show the whole/ }).first().click(); }],
  ['discover-waiting', 'slow', '#/?q=dark+matter'],
  ['discover-empty', 'search-empty', '#/?q=zzz&from=2020'],
  ['discover-error', 'source-limited', '#/?q=stars'],
  ['discover-typed-id', 'default', '#/', async (page) => page.getByRole('textbox').first().fill('1706.03762v7')],
  ['picker', 'default', '#/?category=cs.LG,astro-ph', click(/^Field/)],
  ['picker-filter', 'default', '#/', async (page) => { await click(/^Field/)(page); await page.getByLabel(/Find a category/).fill('learning'); }],
  ['years', 'default', '#/', click(/^Years/)],
  ['scholar-path', 'no-key', '#/?source=scholar&q=sodium+lines'],
  ['scholar-results', 'default', '#/?source=scholar&q=sodium+lines'],
  ['paper', 'default', '#/paper/2611.04127v2'],
  ['paper-long', 'default', '#/paper/2605.11902'],
  ['paper-done', 'default', '#/library', async (page) => page.getByRole('link', { name: 'Attention Is All You Need', exact: true }).click()],
  ['paper-missing', 'default', '#/paper/2699.99999'],
  ['paper-loading', 'slow', '#/paper/2611.04127'],
  ['import', 'default', '#/import'],
  ['import-list', 'default', '#/import', importList],
  ['import-looking', 'default', '#/import', async (page) => { await importList(page); await click(/Look for/)(page); await page.waitForTimeout(450); }],
  ['import-looked', 'default', '#/import', async (page) => { await importList(page); await click(/Look for/)(page); await page.getByText(/found on arXiv/).waitFor(); }],
  ['downloads', 'default', '#/downloads'],
  ['downloads-problems', 'problems', '#/downloads'],
  ['downloads-courtesy', 'courtesy', '#/downloads'],
  ['downloads-paused', 'paused', '#/downloads'],
  ['downloads-waiting', 'waiting-storage', '#/downloads'],
  ['downloads-empty', 'empty', '#/downloads'],
  ['library', 'default', '#/library'],
  ['library-large', 'large', '#/library'],
  ['library-filtered', 'large', '#/library?field=astro-ph&from=2018', async (page) => { await page.getByRole('button', { name: 'Compact' }).click(); await page.getByTestId('library-row').getByRole('checkbox').nth(1).check(); }],
  ['library-empty', 'empty', '#/library'],
  ['library-remove', 'library-only', '#/library', async (page) => { await page.getByTestId('library-row').getByRole('checkbox').first().check(); await page.getByRole('button', { name: 'Remove', exact: true }).click(); }],
  ['reader', 'library-only', '#/library', read()],
  ['reader-find', 'library-only', '#/library', read(async (page) => { await page.keyboard.press('Control+f'); await page.keyboard.type('spectrum'); await page.waitForTimeout(1200); })],
  ['reader-outline', 'library-only', '#/library', read(async (page) => { await page.keyboard.press('o'); await page.waitForTimeout(300); await page.keyboard.press('d'); await page.waitForTimeout(200); })],
  ['reader-dark', 'library-only', '#/library', read(async (page) => { await page.keyboard.press('d'); await page.keyboard.press('d'); await page.keyboard.press('ArrowRight'); await page.waitForTimeout(900); })],
  ['reader-gone', 'pdf-gone', '#/library', async (page) => { await page.getByRole('link', { name: /^Read / }).first().click(); await page.getByText('The file is not there').waitFor(); }],
  ['settings', 'default', '#/settings', (page) => test(page, '/mnt/papers')],
  ['settings-first', 'first-run', '#/settings', (page) => test(page, '/mnt/local')],
  ['settings-init', 'first-run', '#/settings', async (page) => { await test(page, '/mnt/papers'); await click('Initialize')(page); }],
  ['palette', 'default', '#/downloads', async (page) => { await page.keyboard.press('Control+k'); }],
  ['palette-typed', 'default', '#/library', async (page) => { await page.keyboard.press('Control+k'); await page.keyboard.type('qubits'); }],
  ['lost', 'lost', '#/library', (page) => page.getByText('No connection to the server').waitFor()],
  ['unavailable', 'unavailable', '#/'],
  ['not-found', 'default', '#/nothing'],
].filter(([name]) => !only || new RegExp(only).test(name));

await mkdir(out, { recursive: true });
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
const problems = [];
const jobs = [];
for (const width of (process.env.WIDTHS ?? '360,768,1280').split(',').map(Number)) {
  for (const scheme of (process.env.THEMES ?? 'light,dark').split(',')) for (const screen of screens) jobs.push([width, scheme, screen]);
}
async function worker() {
  for (let job = jobs.shift(); job; job = jobs.shift()) {
    const [width, colorScheme, [name, scenario, hash, act]] = job;
    const file = `${name}-${width}-${colorScheme}`;
    const phone = width < 500;
    const context = await browser.newContext({
      viewport: { width, height: phone ? 760 : 860 },
      colorScheme,
      reducedMotion: 'reduce',
      deviceScaleFactor: phone ? 2 : 1,
      isMobile: phone,
      hasTouch: phone,
    });
    if (name === 'discover') await context.addInitScript((recents) => localStorage.setItem('pids.recent', recents), recents);
    const page = await context.newPage();
    page.on('pageerror', (error) => problems.push(`${file}: ${error.message}`));
    // `Array.includes` with a hole: core-js in PDF.js tests the browser, and the development build of Svelte warns.
    page.on('console', (message) => ['error', 'warning'].includes(message.type()) && !/array\.includes/.test(message.text()) && problems.push(`${file}: ${message.text()}`));
    try {
      await page.goto(`${base}/?scenario=${scenario}&freeze=1${hash}`);
      await page.waitForFunction(() => document.fonts.ready.then(() => Boolean(document.querySelector('h1, h2, form'))));
      await page.waitForTimeout(600);
      await act?.(page);
      await page.waitForTimeout(350);
      const over = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      if (over > 0) problems.push(`${file}: overflows by ${over}px`);
      await page.screenshot({ path: `${out}/${file}.png`, fullPage: process.env.FULL === '1' && !/reader|palette|picker|remove|init/.test(name) });
    } catch (error) {
      problems.push(`${file}: ${String(error).split('\n')[0]}`);
    }
    await context.close();
  }
}
await Promise.all([worker(), worker(), worker(), worker()]);
await browser.close();
await server.close();
console.log(problems.length ? [...new Set(problems)].join('\n') : 'no problems');
process.exit(0);
