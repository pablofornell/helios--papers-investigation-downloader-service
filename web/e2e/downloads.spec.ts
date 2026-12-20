import { expect, test } from '@playwright/test';
import { manyPapers } from '../src/mock/data';
import { go, mock, open } from './helpers';

test('the running paper, the line and the problems', async ({ page }) => {
  await open(page, '#/downloads', 'problems');
  const hero = page.getByTestId('job-hero');
  await expect(hero.getByTestId('percent')).toHaveText('30%');
  await expect(hero.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '30');
  await mock(page, (world) => world.change('2611.01893', { done_bytes: 6_000_000 }));
  await expect(hero.getByTestId('percent')).toHaveText('71%');
  await expect(page.getByTestId('job-queued')).toHaveCount(2);
  const failed = page.getByTestId('job-failed');
  await expect(failed).toHaveCount(4);
  await expect(failed.first()).toContainText('The link did not give a PDF');
  await expect(failed.first()).toContainText('Look for another link');

  // A retry goes to the folder of the settings, so another folder is a way out.
  await expect(failed.last()).toContainText('Then retry');
  await expect(failed.last().getByRole('link', { name: 'Open settings' })).toHaveAttribute('href', '#/settings');

  await failed.first().getByRole('button', { name: /^Retry/ }).click();
  await expect(failed).toHaveCount(3);
  await expect(page.getByTestId('job-queued')).toHaveCount(3);
  await page.getByRole('region', { name: /Did not work/ }).getByRole('button', { name: 'Clear all' }).click();
  await expect(failed).toHaveCount(0);
});

test('cancel one, cancel all, and the empty page', async ({ page }) => {
  await open(page, '#/downloads');
  await page.getByTestId('job-queued').first().getByRole('button', { name: /^Cancel/ }).click();
  await expect(page.getByTestId('job-cancelled')).toHaveCount(1);
  await expect(page.getByTestId('announcer')).toContainText('Cancelled:');
  await page.getByRole('button', { name: 'Cancel all' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel them' }).click();
  await expect(page.getByTestId('job-queued')).toHaveCount(0);
  await expect(page.getByTestId('job-cancelled')).toHaveCount(3);
});

test('the countdown explains the courtesy to arXiv', async ({ page }) => {
  await open(page, '#/downloads', 'courtesy');
  const hero = page.getByTestId('job-hero');
  await expect(hero).toHaveAttribute('data-state', 'courtesy');
  await expect(hero.getByTestId('courtesy')).toContainText('PIDS waits between two papers');
  const first = parseInt((await hero.getByTestId('countdown').textContent())!, 10);
  expect(first).toBeLessThanOrEqual(13);
  await expect.poll(async () => parseInt((await hero.getByTestId('countdown').textContent())!, 10)).toBeLessThan(first);
});

test('pause and resume the queue', async ({ page }) => {
  await open(page, '#/downloads');
  await page.getByRole('button', { name: 'Pause the queue' }).click();
  await expect(page.getByText('The queue pauses after this paper.')).toBeVisible();
  await page.getByRole('button', { name: 'Resume the queue' }).click();
  await expect(page.getByRole('button', { name: 'Pause the queue' })).toBeFocused();
});

test('a paper finishes, the next one waits, then starts', async ({ page }) => {
  await open(page, '#/downloads', 'default', false);
  const hero = page.getByTestId('job-hero');
  await expect(page.getByTestId('announcer')).toContainText('Download finished', { timeout: 15_000 });
  await expect(hero).toHaveAttribute('data-state', 'courtesy');
  await expect(hero).toHaveAttribute('data-state', 'runs', { timeout: 20_000 });
});

test('waiting states say why', async ({ page }) => {
  for (const [scenario, text] of [['waiting-storage', 'Waiting for the storage'], ['waiting-source', 'asked for a pause'], ['waiting-network', 'The connection broke']] as const) {
    await open(page, '#/downloads', scenario);
    await expect(page.getByTestId('job-hero')).toContainText(text);
  }
});

test('a long line shows its first part', async ({ page }) => {
  await open(page, '#/downloads', 'busy');
  await expect(page.getByTestId('job-queued')).toHaveCount(50);
  await page.getByRole('button', { name: 'Show 70 more' }).click();
  await expect(page.getByTestId('job-queued')).toHaveCount(120);
});

test('every failed and every cancelled paper can be reached', async ({ page }) => {
  await open(page, '#/downloads', 'many-problems');
  for (const [state, name, total] of [['failed', /^Did not work/, 120], ['cancelled', /^Cancelled/, 130]] as const) {
    const rows = page.getByTestId(`job-${state}`);
    await expect(rows).toHaveCount(50);
    const more = page.getByRole('region', { name }).getByRole('button', { name: /^Show \d+ more$/ });
    await expect(more).toHaveText(`Show ${total - 50} more`);
    await more.click();
    await expect(rows).toHaveCount(total);
    await expect(more).toHaveCount(0);
  }
});

test('a link to a job far down in its list brings it into view', async ({ page }) => {
  await open(page, '#/library', 'many-problems');
  const far = manyPapers(250)[90]!.arxiv_id!;
  // The mock is a module that loads after the page: wait for it, as `mock()` does.
  await page.waitForFunction('window.__mock !== undefined');
  const id = await page.evaluate((far) => (window as unknown as { __mock: { idOf(one: string): string } }).__mock.idOf(far), far);
  await go(page, `#/downloads?job=${id}`);
  await expect(page.locator(`#job-${id}`)).toBeFocused();
  await expect(page.getByTestId('job-failed')).toHaveCount(120);
});
