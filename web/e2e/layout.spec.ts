import { expect, test } from '@playwright/test';
import { ATTENTION, open, overflow } from './helpers';

const screens: [string, string][] = [
  ['#/', 'login'],
  ['#/', 'default'],
  ['#/', 'first-run'],
  ['#/?q=the', 'default'],
  ['#/?category=cs.LG,astro-ph.GA,math&from=2001&to=2026&sort=updated', 'default'],
  ['#/?q=x', 'source-down'],
  ['#/?source=scholar&q=lines', 'default'],
  ['#/?source=scholar&q=lines', 'no-key'],
  ['#/paper/2605.11902', 'default'],
  ['#/paper/2611.01893', 'default'],
  ['#/import', 'default'],
  ['#/import?text=https%3A%2F%2Fphysics.example.org%2Fa%2F21.pdf', 'default'],
  ['#/downloads', 'problems'],
  ['#/downloads', 'courtesy'],
  ['#/library', 'default'],
  ['#/library?field=cs', 'large'],
  ['#/settings', 'default'],
  ['#/nothing', 'default'],
];

for (const width of [360, 768, 1280, 2200]) {
  test(`no horizontal overflow at ${width}px`, async ({ page }) => {
    test.setTimeout(120_000);
    await page.setViewportSize({ width, height: 800 });
    for (const [hash, scenario] of screens) {
      await open(page, hash, scenario);
      await expect(page.getByRole('heading').first()).toBeAttached();
      await page.waitForTimeout(250);
      expect(await overflow(page), `${scenario} ${hash}`).toBeLessThanOrEqual(0);
    }
    // A paper of the library has the most facts: long paths and a hash.
    await open(page, '#/library');
    await page.getByRole('link', { name: ATTENTION, exact: true }).click();
    await expect(page.getByTestId('file-facts')).toBeVisible();
    expect(await overflow(page), 'paper of the library').toBeLessThanOrEqual(0);
  });
}

test('on a phone: tabs, picker with its way back, dialogs that fit', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 700 });
  await open(page);
  await page.getByRole('button', { name: /^Field/ }).click();
  const picker = page.getByRole('dialog');
  await picker.getByRole('button', { name: 'Astrophysics' }).click();
  await picker.getByRole('checkbox', { name: /Solar and Stellar/ }).check();
  await picker.getByRole('button', { name: 'All fields' }).click();
  await expect(picker.getByRole('button', { name: /Astrophysics 1 chosen/ })).toBeVisible();
  const box = (await picker.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(360);
  expect(box.y + box.height).toBeLessThanOrEqual(700);
  await picker.getByRole('button', { name: 'Apply' }).click();
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Solar and Stellar Astrophysics');
  await page.getByRole('navigation', { name: 'Main' }).last().getByRole('link', { name: /Downloads/ }).click();
  await expect(page.getByTestId('job-hero')).toBeVisible();
});

test('the reader fits a phone', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 700 });
  await open(page, '#/library', 'library-only');
  await page.getByRole('link', { name: /^Read Attention/ }).click();
  await expect(page.locator('.textLayer span').first()).toBeAttached();
  expect(await overflow(page)).toBeLessThanOrEqual(0);
  const width = await page.locator('.page').first().evaluate((element) => element.getBoundingClientRect().width);
  expect(width).toBeLessThanOrEqual(360);
  expect(width).toBeGreaterThan(300);
  for (const button of await page.locator('[data-testid="reader"] header').getByRole('button').all()) {
    const box = await button.boundingBox();
    if (box) expect(box.x + box.width).toBeLessThanOrEqual(360);
  }
});
