import { expect, test } from '@playwright/test';
import { asked, ATTENTION, go, mock, open, TITLE } from './helpers';

test('the paper page: facts, author search, BibTeX, download', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await open(page, '#/paper/2611.01893v1', 'empty');
  const paper = page.getByTestId('paper-page');
  await expect(paper.getByRole('heading', { level: 1 })).toHaveText('The Hα Line of Quiet Dwarf Stars as a Clock and a Thermometer');
  await expect(paper).toContainText('3800 and 9100 Å');
  await expect(paper.getByRole('link', { name: /10.1000\/example.2026.118/ })).toHaveAttribute('href', 'https://doi.org/10.1000/example.2026.118');
  await expect(paper.getByRole('link', { name: /Page on arXiv/ })).toHaveAttribute('href', 'https://arxiv.org/abs/2611.01893v1');
  await paper.getByRole('button', { name: 'BibTeX' }).click();
  await expect(paper.getByRole('button', { name: 'Copied' })).toBeVisible();
  const text = await page.evaluate(() => navigator.clipboard.readText());
  expect(text).toContain('@misc{carrasco2026h,');
  expect(text).toContain('eprint = {2611.01893}');
  await paper.getByRole('button', { name: /^Download/ }).click();
  await expect(paper.getByRole('link', { name: /In the queue/ })).toBeVisible();
  await paper.getByRole('link', { name: 'Inés Carrasco' }).click();
  await expect(page.getByTestId('paper')).toHaveCount(1);
  expect(await asked(page, '/search')).toEqual(['GET /search?author=%22In%C3%A9s+Carrasco%22&sort=submitted']);
});

test('a paper of the library shows its file and how it was checked, and asks arXiv nothing', async ({ page }) => {
  await open(page, '#/library');
  await page.getByRole('link', { name: ATTENTION, exact: true }).click();
  const facts = page.getByTestId('file-facts');
  await expect(facts).toContainText('/mnt/papers/2017/');
  await expect(facts).toContainText('All announced bytes arrived');
  await expect(page.getByTestId('paper-page')).toContainText('The dominant sequence');
  expect(await asked(page, '/paper')).toEqual([]);
  await expect(page.locator('body')).not.toContainText(/checksum/i);
  await page.getByRole('button', { name: 'Remove from the library' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove', exact: true }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Library');
  await expect(page.getByRole('link', { name: ATTENTION, exact: true })).toHaveCount(0);
});

test('unknown papers and entries are explained', async ({ page }) => {
  await open(page, '#/paper/2699.99999');
  await expect(page.getByRole('alert')).toContainText('arXiv has no paper with the id 2699.99999');
  await open(page, '#/library/nothing');
  await expect(page.getByRole('alert')).toContainText('not in PIDS any more');
});

test('thousands of authors stay short until asked', async ({ page }) => {
  await open(page, '#/paper/2605.11902');
  const paper = page.getByTestId('paper-page');
  await expect(paper.getByRole('heading', { level: 1 })).toContainText('B⁰ₛ → μ⁺μ⁻γ');
  await expect(paper.getByRole('button', { name: 'and 2,860 more' })).toBeVisible();
});

test('a newer version can be downloaded beside an old one', async ({ page }) => {
  const queued = page.getByRole('link', { name: /In the queue/ });
  const read = page.getByRole('link', { name: `Read ${TITLE}` });
  await open(page, '#/paper/2611.04127v1', 'empty');
  await page.getByRole('button', { name: `Download ${TITLE}` }).click();
  await expect(queued).toBeVisible();
  await mock(page, (world) => world.change('2611.04127', { state: 'done' }));
  await expect(read).toBeVisible();
  const first = await read.getAttribute('href');

  await go(page, '#/paper/2611.04127v2');
  await page.getByRole('button', { name: `Download version 2 of ${TITLE}` }).click();
  await expect(queued).toBeVisible();
  await mock(page, (world) => world.change('2611.04127', { state: 'done' }));
  await expect(read).toBeVisible();
  expect(await read.getAttribute('href')).not.toBe(first);
  const sent = await mock(page, (world) => world.requests.filter((one) => one.path === '/jobs' && one.method === 'POST').map((one) => one.body!.items));
  expect(sent).toEqual([[{ source: 'arxiv', id: '2611.04127v1' }], [{ source: 'arxiv', id: '2611.04127v2' }]]);

  // Both are there, and each page opens its own version.
  await go(page, '#/paper/2611.04127v1');
  await expect(page.getByTestId('paper-page')).toContainText('Version 1');
  await expect(read).toHaveAttribute('href', first!);
  await go(page, '#/library');
  await expect(page.getByTestId('library-row')).toHaveCount(2);
});
