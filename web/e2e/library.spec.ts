import { readFile } from 'node:fs/promises';
import { expect, test } from '@playwright/test';
import { asked, ATTENTION, open } from './helpers';

test('search, filters and sort answer at once and stay in the address', async ({ page }) => {
  await open(page, '#/library');
  await expect(page.getByTestId('library-row')).toHaveCount(5);
  await page.getByLabel('Search the library').fill('VASWANI 2017');
  await expect(page.getByTestId('library-row')).toHaveCount(1);
  await expect(page.getByTestId('library-count')).toHaveText('1 of 5 papers');
  expect(page.url()).toContain('q=VASWANI+2017');
  await page.getByRole('button', { name: 'Clear the search' }).click();
  await page.getByRole('button', { name: /^Source/ }).click();
  await page.getByRole('option', { name: 'Other sites' }).click();
  await expect(page.getByTestId('library-row')).toHaveCount(1);
  await expect(page.getByTestId('library-row')).toContainText('journals.example.org');
  await page.getByRole('button', { name: 'Remove filters' }).click();
  await page.getByRole('button', { name: /^Sort/ }).click();
  await page.getByRole('option', { name: 'Title' }).click();
  // "A Field Guide" sorts below F, "Attention" below A.
  await expect(page.getByTestId('library-row').first()).toContainText(ATTENTION);
});

test('the overview filters by field and by years', async ({ page }) => {
  await open(page, '#/library', 'large');
  const overview = page.getByTestId('overview');
  await overview.getByRole('button', { name: /^Astrophysics/ }).click();
  await expect(page).toHaveURL(/field=astro-ph/);
  const year = overview.getByRole('button', { name: /^2024:/ });
  const label = (await year.getAttribute('aria-label'))!;
  const part = Number(/: ([\d,]+)/.exec(label)![1]);
  await year.click();
  await expect(page.getByTestId('library-count')).toHaveText(`${part} of 2,000 papers`);
  await overview.getByRole('button', { name: /^2021:/ }).click({ modifiers: ['Shift'] });
  await expect(page).toHaveURL(/from=2021&to=2024/);
  await overview.getByRole('button', { name: /^Astrophysics/ }).click();
  await expect(page).not.toHaveURL(/field=/);
});

test('2000 papers stay fast: few rows in the page, quick search', async ({ page }) => {
  await open(page, '#/library', 'large');
  await expect(page.getByTestId('library-count')).toHaveText('2,000 papers');
  expect(await page.getByTestId('library-row').count()).toBeLessThan(45);
  await page.mouse.wheel(0, 90_000);
  await expect(page.getByRole('listitem').filter({ has: page.getByTestId('library-row') }).first()).toHaveAttribute('aria-posinset', /\d{3}/);
  await expect(page.getByTestId('library-row').first()).toBeAttached();
  const ms = await page.evaluate(async () => {
    const input = document.querySelector<HTMLInputElement>('input[aria-label="Search the library"]')!;
    const start = performance.now();
    for (const text of ['g', 'ga', 'gal', 'gala', 'galax']) {
      input.value = text;
      input.dispatchEvent(new Event('input', { bubbles: true }));
      await new Promise(requestAnimationFrame);
    }
    return (performance.now() - start) / 5;
  });
  expect(ms).toBeLessThan(250);
  await expect(page.getByTestId('library-count')).not.toHaveText('2,000 papers');
});

test('compact view, selection and BibTeX export', async ({ page }) => {
  await open(page, '#/library');
  await page.getByRole('button', { name: 'Compact' }).click();
  await page.getByTestId('library-row').nth(0).getByRole('checkbox').check();
  await page.getByTestId('library-row').nth(2).getByRole('checkbox').click({ modifiers: ['Shift'] });
  await expect(page.getByTestId('batch')).toContainText('3 papers selected');
  const [file] = await Promise.all([page.waitForEvent('download'), page.getByTestId('batch').getByRole('button', { name: 'Export BibTeX' }).click()]);
  expect(file.suggestedFilename()).toBe('papers.bib');
  expect((await readFile(await file.path(), 'utf8')).match(/@misc/g)).toHaveLength(3);
  expect(await asked(page, '/bibtex')).toHaveLength(1);
  // The view is remembered.
  await page.reload();
  await expect(page.getByRole('button', { name: 'Compact' })).toHaveAttribute('aria-pressed', 'true');
});

test('no match and an empty library help on', async ({ page }) => {
  await open(page, '#/library?q=zzzz');
  await expect(page.getByRole('heading', { name: 'No paper matches' })).toBeVisible();
  await open(page, '#/library', 'empty');
  await expect(page.getByRole('link', { name: 'Find papers' })).toBeVisible();
});

const keysOf = (text: string): string[] => [...text.matchAll(/^@misc\{(.+),$/gm)].map((match) => match[1]!);

test('an export of many papers has each citation key once', async ({ page }) => {
  await open(page, '#/library', 'large');
  const [whole] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Export 2,000 papers as BibTeX' }).click()]);
  const all = keysOf(await readFile(await whole.path(), 'utf8'));
  expect(all).toHaveLength(2000);
  expect(new Set(all).size).toBe(2000);
  // The whole library is one question without ids.
  expect(await asked(page, '/bibtex')).toEqual(['GET /bibtex']);

  await page.getByTestId('overview').getByRole('button', { name: /^Computer Science/ }).click();
  await page.getByRole('checkbox', { name: /^Select [\d,]+$/ }).check();
  const [part] = await Promise.all([page.waitForEvent('download'), page.getByTestId('batch').getByRole('button', { name: 'Export BibTeX' }).click()]);
  const some = keysOf(await readFile(await part.path(), 'utf8'));
  expect(some.length).toBeGreaterThan(200);
  expect(await page.getByTestId('library-count').textContent()).toContain(`${some.length} of`);
  expect(new Set(some).size).toBe(some.length);
  expect(some.some((key) => key.endsWith('-2'))).toBe(true);
  expect(await asked(page, '/bibtex')).toHaveLength(1 + Math.ceil(some.length / 100));
});
