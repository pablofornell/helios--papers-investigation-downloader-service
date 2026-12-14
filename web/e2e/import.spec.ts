import { expect, test, type Page } from '@playwright/test';
import { manyPapers } from '../src/mock/data';
import { asked, go, mock, open } from './helpers';

const BIB = `@article{zielinski2026, title = {Fewer Qubits for the Same Surface Code}, author = {Zieliński, Tomasz and Raman, Priya}, year = {2026}
}
@article{unknown1999, title = {A Title that arXiv does not have}, author = {Nobody, Nora}, year = {1999}
}
2611.04127
https://physics.example.org/a/21.pdf
not a paper`;

test('reads a mixed list, finds missing files and downloads the chosen', async ({ page }) => {
  await open(page, '#/import', 'empty');
  await page.getByLabel('BibTeX, arXiv ids or links').fill(BIB);
  await page.getByRole('button', { name: 'Read the list' }).click();
  const rows = page.getByTestId('import-row');
  await expect(rows).toHaveCount(4);
  await expect(page.getByTestId('import-summary')).toContainText('2 ready, 2 without a file.');
  await expect(page.getByTestId('import-summary')).toContainText('1 line was not understood.');
  await page.getByRole('button', { name: 'Look for 2 on arXiv' }).click();
  await expect(rows.nth(0)).toContainText('Found on arXiv, 2610.18872v1');
  await expect(rows.nth(1)).toContainText('Not on arXiv');
  await expect(page.getByTestId('look')).toContainText('1 of 2 papers found on arXiv');
  expect(await asked(page, '/match')).toEqual([
    'GET /match?title=Fewer+Qubits+for+the+Same+Surface+Code&author=Zieli%C5%84ski',
    'GET /match?title=A+Title+that+arXiv+does+not+have&author=Nobody',
  ]);

  // A PDF link has no title, so it needs one first.
  const download = page.getByRole('button', { name: 'Download 3 papers' });
  await expect(download).toBeDisabled();
  await rows.nth(3).getByLabel('Title').fill('A Cheap Spectrograph');
  await download.click();
  await expect(rows.nth(0)).toContainText('In the queue');
  await expect(rows.nth(3)).toContainText('In the queue');
  const [request] = await mock(page, (world) => world.requests.filter((one) => one.path === '/jobs' && one.method === 'POST'));
  expect(request!.body).toEqual({
    items: [
      { source: 'arxiv', id: '2610.18872v1' },
      { source: 'arxiv', id: '2611.04127' },
      { source: 'web', pdf_url: 'https://physics.example.org/a/21.pdf', title: 'A Cheap Spectrograph', authors: [], year: null, doi: null, page_url: null },
    ],
  });
});

test('the search for files can stop, and goes on from another page', async ({ page }) => {
  await open(page, '#/import', 'empty');
  const many = Array.from({ length: 12 }, (_, i) => `@misc{key${i}, title = {Missing ${i}}, year = {2000}\n}`).join('\n');
  await page.getByLabel('BibTeX, arXiv ids or links').fill(many);
  await page.keyboard.press('Control+Enter');
  await page.getByRole('button', { name: 'Look for 12 on arXiv' }).click();
  await expect(page.getByRole('progressbar', { name: 'Search on arXiv' })).toHaveAttribute('aria-valuenow', /[2-9]/);
  await page.getByRole('navigation', { name: 'Main' }).first().getByRole('link', { name: 'Library' }).click();
  await page.waitForTimeout(600);
  await page.getByRole('navigation', { name: 'Main' }).first().getByRole('link', { name: 'Import' }).click();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByTestId('look')).toContainText('before the stop');
  expect((await asked(page, '/match')).length).toBeLessThan(12);
});

test('a .bib file, a large list in batches, and papers that are there already', async ({ page }) => {
  await open(page, '#/import');
  const ids = ['1706.03762', ...Array.from({ length: 130 }, (_, i) => `2601.${String(i + 10000)}`)].join('\n');
  await page.getByLabel('Open a file').setInputFiles({ name: 'list.bib', mimeType: 'text/plain', buffer: Buffer.from(ids) });
  await expect(page.getByTestId('import-row')).toHaveCount(131);
  await expect(page.getByTestId('import-row').first()).toContainText('In your library');
  await page.getByRole('button', { name: 'Download 130 papers' }).click();
  await expect(page.getByTestId('import-row').nth(5)).toContainText('arXiv does not have this paper');
  const sizes = await mock(page, (world) => world.requests.filter((one) => one.path === '/jobs' && one.method === 'POST').map((one) => (one.body!.items as unknown[]).length));
  expect(sizes).toEqual([100, 30]);
});

test('text without papers is explained', async ({ page }) => {
  await open(page, '#/import');
  await page.getByLabel('BibTeX, arXiv ids or links').fill('hello there');
  await page.getByRole('button', { name: 'Read the list' }).click();
  await expect(page.getByRole('alert').filter({ hasText: 'No papers in this text' })).toBeVisible();
});

const missing = (...titles: string[]) => titles.map((title, i) => `@misc{key${i}, title = {${title}}, year = {2000}\n}`).join('\n');
async function readList(page: Page, text: string): Promise<void> {
  await page.getByLabel('BibTeX, arXiv ids or links').fill(text);
  await page.getByRole('button', { name: /^Read (?:the list|again)$/ }).click();
}

test('a title that the server cannot search for does not stop the others', async ({ page }) => {
  await open(page, '#/import', 'empty');
  await readList(page, missing('long '.repeat(80).trim(), '???', 'Fewer Qubits for the Same Surface Code'));
  await page.getByRole('button', { name: 'Look for 3 on arXiv' }).click();
  const rows = page.getByTestId('import-row');
  await expect(rows.nth(2)).toContainText('Found on arXiv, 2610.18872v1');
  await expect(rows.nth(0)).toHaveAttribute('data-state', 'none');
  await expect(rows.nth(1)).toHaveAttribute('data-state', 'none');
  await expect(page.getByTestId('look')).toContainText('1 of 3 papers found on arXiv');
  await expect(page.getByTestId('look')).not.toContainText('before the stop');
  await expect(page.getByText('The search stopped here.')).toHaveCount(0);
});

test('a new list gets nothing from the search of the old one', async ({ page }) => {
  await open(page, '#/import', 'empty');
  const look = page.getByTestId('look');
  const many = missing(...Array.from({ length: 12 }, (_, i) => `Missing ${i}`));
  for (const clear of [false, true]) {
    await readList(page, many);
    await page.getByRole('button', { name: 'Look for 12 on arXiv' }).click();
    await expect(page.getByRole('progressbar', { name: 'Search on arXiv' })).toHaveAttribute('aria-valuenow', /[1-9]/);
    if (clear) await page.getByRole('button', { name: 'Clear', exact: true }).click();
    await readList(page, missing('Another one', 'And one more'));
    await expect(page.getByTestId('import-row')).toHaveCount(2);
    // Longer than one answer of the mock takes.
    await page.waitForTimeout(600);
    await expect(look.getByRole('button', { name: 'Look for 2 on arXiv' })).toBeVisible();
    await expect(look).not.toContainText('found on arXiv');
  }
});

test('a PDF link with a fragment is the same paper as without it', async ({ page }) => {
  await open(page, '#/import', 'empty');
  await readList(page, 'https://physics.example.org/a/21.pdf#page=2');
  const row = page.getByTestId('import-row');
  await row.getByLabel('Title').fill('A Cheap Spectrograph');
  await page.getByRole('button', { name: 'Download 1 paper' }).click();
  await expect(row).toContainText('In the queue');
  await readList(page, 'https://physics.example.org/a/21.pdf#page=2');
  await expect(page.getByTestId('import-summary')).toContainText('1 already in PIDS');
  await expect(row).toHaveAttribute('data-state', 'here');
});

test('a list that is too long says so', async ({ page }) => {
  await open(page, '#/import', 'empty');
  await readList(page, Array.from({ length: 201 }, (_, i) => `2601.${10000 + i}`).join('\n'));
  const problem = page.getByRole('alert').filter({ hasText: 'More than 200 papers' });
  await expect(problem).toContainText('Import the list in parts.');
  await expect(page.getByText('No papers in this text')).toHaveCount(0);
});

test('a mixed list over 100: the second request fails, and only its papers are sent again', async ({ page }) => {
  await open(page, '#/import', 'empty');
  const ids = manyPapers(127).map((paper) => paper.arxiv_id!);
  const web = [1, 2].map((i) => `@misc{web${i}, title = {Web paper ${i}}, year = {2020}, url = {https://example.org/${i}.pdf}\n}`);
  // 2 links, 97 papers of arXiv and one that arXiv does not have are the first 100.
  await readList(page, [...web, ...ids.slice(0, 97), '2612.99999', ...ids.slice(97)].join('\n'));
  await mock(page, (world) => world.fail('POST /jobs', 1));
  await page.getByRole('button', { name: 'Download 130 papers' }).click();
  await expect(page.getByText('99 papers added to the queue').first()).toBeAttached();
  const rows = (state: string) => page.locator(`[data-testid="import-row"][data-state="${state}"]`);
  await expect(rows('here')).toHaveCount(99);
  await expect(rows('refused')).toHaveCount(1);
  await expect(rows('refused')).toContainText('arXiv does not have this paper');
  await expect(rows('ready')).toHaveCount(30);
  await page.getByRole('button', { name: 'Download 30 papers' }).click();
  await expect(rows('here')).toHaveCount(129);
  const sent = await mock(page, (world) => world.requests.filter((one) => one.path === '/jobs' && one.method === 'POST').map((one) => one.body!.items as { id?: string }[]));
  expect(sent.map((items) => items.length)).toEqual([100, 30, 30]);
  expect(sent[2]).toEqual(sent[1]);
  expect(sent[2]!.map((item) => item.id)).toEqual(ids.slice(97));
});

test('a chosen paper that gets a job on another page leaves the selection', async ({ page }) => {
  await open(page, '#/import', 'empty');
  await readList(page, '2611.04127\n2610.18872');
  await expect(page.getByRole('button', { name: 'Download 2 papers' })).toBeEnabled();
  await go(page, '#/paper/2611.04127');
  await page.getByTestId('paper-page').getByRole('button', { name: /^Download/ }).click();
  await expect(page.getByRole('link', { name: /In the queue/ })).toBeVisible();
  await go(page, '#/downloads');
  await page.getByRole('button', { name: /^Cancel/ }).first().click();
  await expect(page.getByTestId('job-cancelled')).toHaveCount(1);
  await go(page, '#/import');
  await page.getByRole('button', { name: 'Download 1 paper' }).click();
  await expect(page.getByTestId('import-row').nth(1)).toContainText('In the queue');
  const sent = await mock(page, (world) => world.requests.filter((one) => one.path === '/jobs' && one.method === 'POST').map((one) => one.body!.items));
  expect(sent.at(-1)).toEqual([{ source: 'arxiv', id: '2610.18872' }]);
});
