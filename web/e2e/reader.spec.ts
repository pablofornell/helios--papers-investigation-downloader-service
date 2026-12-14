import { expect, test, type Page } from '@playwright/test';
import { ATTENTION, mock, open } from './helpers';

async function read(page: Page, scenario = 'library-only'): Promise<void> {
  await open(page, '#/library', scenario);
  await page.getByRole('link', { name: `Read ${ATTENTION}` }).click();
  if (scenario === 'library-only') await expect(page.locator('.textLayer span').first()).toBeAttached();
}

test('pages are virtual, and the page field, keys and zoom work', async ({ page }) => {
  await read(page);
  await expect(page.getByTestId('page-count')).toHaveText('of 12');
  expect(await page.locator('.page canvas').count()).toBeLessThan(8);
  const field = page.getByRole('textbox', { name: 'Page' });
  await expect(field).toHaveValue('1');
  await page.keyboard.press('ArrowRight');
  await expect(field).toHaveValue('2');
  await field.fill('9');
  await page.keyboard.press('Enter');
  await expect(field).toHaveValue('9');
  await expect(page.locator('.page[data-page-number="9"] .textLayer span').first()).toBeAttached();
  const zoom = page.getByTestId('zoom');
  const before = parseInt((await zoom.textContent())!, 10);
  await page.keyboard.press('+');
  await expect.poll(async () => parseInt((await zoom.textContent())!, 10)).toBeGreaterThan(before);
  await zoom.click();
  const [pageWidth, viewWidth] = await page.evaluate(() => [document.querySelector('.page')!.clientWidth, document.querySelector('[data-testid="pages"]')!.clientWidth]);
  expect(pageWidth! / viewWidth!).toBeGreaterThan(0.93);
  await expect(field).toHaveValue('9');
});

test('left and right move a page that is wider than the screen, and n and p still turn it', async ({ page }) => {
  await read(page);
  const pages = page.getByTestId('pages');
  const field = page.getByRole('textbox', { name: 'Page' });
  const left = () => pages.evaluate((element) => element.scrollLeft);
  while (await pages.evaluate((element) => element.scrollWidth <= element.clientWidth + 100)) await page.keyboard.press('+');
  await page.waitForTimeout(300);
  const before = await left();
  await page.keyboard.press('ArrowRight');
  await expect.poll(left).toBeGreaterThan(before);
  await expect(field).toHaveValue('1');
  await page.keyboard.press('n');
  await expect(field).toHaveValue('2');
});

test('the page is remembered for each paper', async ({ page }) => {
  await read(page);
  await page.getByRole('textbox', { name: 'Page' }).fill('5');
  await page.keyboard.press('Enter');
  await page.getByRole('link', { name: 'About this paper' }).click();
  await expect(page.getByText('You stopped at page 5 of 12')).toBeVisible();
  await page.getByRole('link', { name: `Read ${ATTENTION}` }).click();
  await expect(page.getByRole('textbox', { name: 'Page' })).toHaveValue('5');
});

test('news about the paper and a new connection do not open it again', async ({ page }) => {
  await read(page);
  await page.locator('.textLayer').first().evaluate((element) => element.setAttribute('data-same', ''));
  await mock(page, (world) => {
    world.change('1706.03762', {});
    world.drop();
  });
  await mock(page, (world) => world.restore());
  await expect.poll(() => mock(page, (world) => world.streams().opened), { timeout: 20_000 }).toBeGreaterThan(1);
  await expect.poll(() => mock(page, (world) => world.streams().open)).toBe(1);
  await page.waitForTimeout(300);
  await expect(page.locator('[data-same]')).toHaveCount(1);
  expect(await mock(page, (world) => world.requests.filter((one) => one.path.endsWith('/pdf')).length)).toBe(1);
});

test('find goes from match to match', async ({ page }) => {
  await read(page);
  await page.keyboard.press('Control+f');
  await page.getByPlaceholder('Find in this paper').fill('calibration');
  await expect(page.getByTestId('matches')).toHaveText(/^1 of \d+$/);
  await expect(page.locator('.textLayer .highlight').first()).toBeAttached();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('matches')).toHaveText(/^2 of \d+$/);
  await page.getByPlaceholder('Find in this paper').fill('zzzz');
  await expect(page.getByTestId('matches')).toHaveText('No match');
  await page.keyboard.press('Escape');
  await expect(page.getByPlaceholder('Find in this paper')).toHaveCount(0);
});

test('contents, and the way back after a jump', async ({ page }) => {
  await read(page);
  await page.getByRole('button', { name: 'Contents', exact: true }).click();
  await page.getByRole('navigation', { name: 'Contents' }).getByRole('button', { name: '4 Results' }).click();
  await expect(page.getByRole('textbox', { name: 'Page' })).toHaveValue('4');
  await page.getByRole('button', { name: 'Back to page 1' }).click();
  await expect(page.getByRole('textbox', { name: 'Page' })).toHaveValue('1');
});

test('links: http opens safely, others do nothing, and no script or form is there', async ({ page }) => {
  const dialogs: string[] = [];
  page.on('dialog', (dialog) => {
    dialogs.push(dialog.message());
    void dialog.dismiss();
  });
  await read(page);
  const links = page.locator('.page[data-page-number="1"] .annotationLayer a');
  await expect(links.first()).toBeAttached();
  const found = await links.evaluateAll((list) => list.map((a) => [a.getAttribute('href'), a.getAttribute('target'), a.getAttribute('rel')]));
  expect(found[0]).toEqual(['https://example.org/code', '_blank', 'noopener noreferrer']);
  expect(found.filter(([href]) => href && /^(mailto|javascript|data|file):/i.test(href))).toEqual([]);
  await expect(page.locator('.annotationLayer :is(input, textarea, select, form)')).toHaveCount(0);
  expect(dialogs).toEqual([]);
});

test('text selection works from the text and from the margin', async ({ page }) => {
  await read(page);
  const line = page.locator('.page[data-page-number="1"] .textLayer span', { hasText: 'We measure the line shapes' }).first();
  const box = (await line.boundingBox())!;
  const selected = () => page.evaluate(() => getSelection()!.toString());
  await page.mouse.move(box.x + 4, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height / 2, { steps: 6 });
  await page.mouse.up();
  expect(await selected()).toContain('We measure');

  // A press beside the text, then a drag over two lines.
  await page.mouse.move(box.x - 40, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.6, box.y + box.height * 2, { steps: 8 });
  await page.mouse.up();
  const text = await selected();
  expect(text.replace(/\s+/g, ' ')).toContain('We measure the line shapes of the sample');
  expect(text.length).toBeLessThan(400);
  // A plain click beside the text clears it.
  await page.mouse.click(box.x - 40, box.y);
  expect(await selected()).toBe('');
});

test('the light of the page is remembered', async ({ page }) => {
  await read(page);
  await page.getByRole('button', { name: /^Bright page/ }).click();
  await page.getByRole('button', { name: /^Dim page/ }).click();
  await expect(page.getByTestId('reader')).toHaveAttribute('data-light', 'dark');
  await page.reload();
  await expect(page.getByTestId('reader')).toHaveAttribute('data-light', 'dark');
});

test('problems with the file are explained', async ({ page }) => {
  await read(page, 'pdf-gone');
  await expect(page.getByRole('alert')).toContainText('The file is not there');
  await read(page, 'pdf-broken');
  await expect(page.getByRole('alert')).toContainText('This PDF did not open');
  await open(page, '#/library/nothing/read');
  await expect(page.getByRole('alert')).toContainText('This paper was not found');
  await open(page, '#/downloads');
  const id = await mock(page, (world) => world.idOf('2611.01893'));
  await page.goto(`/?scenario=default&freeze=1#/library/${id}/read`);
  await expect(page.getByRole('alert')).toContainText('This paper is not downloaded');
});
