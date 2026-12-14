import { expect, test } from '@playwright/test';
import { mock, open, paste } from './helpers';
import { emulateVisibility, setVisible } from './visibility';

test('the palette opens pages, papers and pasted links', async ({ page }) => {
  await open(page);
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await page.keyboard.press('Control+k');
  const palette = page.getByRole('dialog', { name: 'Search or jump to' });
  await palette.getByRole('combobox').fill('vaswani');
  await expect(palette.getByRole('option').first()).toContainText('Attention Is All You Need');
  await expect(palette.getByRole('option', { name: 'Search arXiv for “vaswani”' })).toBeVisible();
  await palette.getByRole('combobox').fill('1706.03762');
  await expect(palette.getByRole('option').first()).toHaveText('Open arXiv paper 1706.03762');
  await palette.getByRole('combobox').fill('');
  await paste(palette.getByRole('combobox'), 'arXiv:2611.04127v2');
  await expect(palette).toHaveCount(0);
  await expect(page.getByTestId('paper-page')).toContainText('Reading Backwards');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('sett');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Settings');
});

test('a lost connection shows and comes back', async ({ page }) => {
  await open(page, '#/library');
  await expect(page.getByTestId('library-row').first()).toBeVisible();
  await mock(page, (world) => world.drop());
  await expect(page.getByText('No connection to the server')).toBeVisible();
  await expect(page.getByTestId('library-row').first()).toBeVisible();
  await mock(page, (world) => world.restore());
  await expect(page.getByText('No connection to the server')).toHaveCount(0, { timeout: 20_000 });
});

test('a hidden tab closes the stream and opens it again', async ({ page }) => {
  await emulateVisibility(page);
  await open(page, '#/downloads');
  await expect(page.getByTestId('job-hero')).toBeVisible();
  await setVisible(page, false);
  await expect.poll(() => mock(page, (world) => world.streams().open), { timeout: 20_000 }).toBe(0);
  await setVisible(page, true);
  await expect.poll(() => mock(page, (world) => world.streams().open)).toBe(1);
  await expect(page.getByText('No connection to the server')).toHaveCount(0);
});

test('the server is away: the page waits and says so', async ({ page }) => {
  await open(page, '#/', 'offline');
  await expect(page.getByRole('alert')).toContainText('PIDS does not answer');
  await mock(page, (world) => world.restore());
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Find a paper');
});

test('keyboard: skip link, focus on the new page, slash for search', async ({ page }) => {
  await open(page);
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await page.keyboard.press('Tab');
  await expect(page.getByRole('link', { name: 'Skip to content' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('#main')).toBeFocused();
  await page.keyboard.press('/');
  await expect(page.getByRole('textbox', { name: 'Search arXiv' })).toBeFocused();
  await page.getByRole('navigation', { name: 'Main' }).first().getByRole('link', { name: 'Library' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Library' })).toBeFocused();
});

test('text from strangers is only text', async ({ page }) => {
  await open(page, '#/downloads');
  await expect(page.getByTestId('job-hero')).toBeVisible();
  await page.evaluate(() => {
    const world = (window as never as { __mock: { change(id: string, patch: object): void } }).__mock;
    const paper = { key: 'web:x', source: 'web', arxiv_id: null, version: null, title: '<img src=x onerror="window.hit=1"><b>Bold</b>', authors: ['<script>window.hit=1</script>'], abstract: null, published: null, updated: null, year: null, primary_category: null, categories: [], doi: null, journal_ref: null, comment: null, page_url: 'javascript:alert(1)', pdf_url: 'javascript:alert(2)' };
    world.change('2611.01893', { paper });
  });
  const hero = page.getByTestId('job-hero');
  await expect(hero).toContainText('<img src=x onerror="window.hit=1"><b>Bold</b>');
  await hero.getByRole('heading').getByRole('link').click();
  await expect(page.getByTestId('paper-page')).toContainText('<img src=x');
  await expect(page.locator('a[href^="javascript"], main img, main b')).toHaveCount(0);
  expect(await page.evaluate(() => (window as never as { hit?: number }).hit)).toBeUndefined();
});
