import { expect, test } from '@playwright/test';
import { asked, mock, open, paste, searchField, TITLE } from './helpers';

test('search asks only on Enter, and the address keeps it', async ({ page }) => {
  await open(page);
  await searchField(page).pressSequentially('sequence models');
  await page.waitForTimeout(400);
  expect(await asked(page, '/search')).toEqual([]);
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('paper').first()).toContainText(TITLE);
  expect(await asked(page, '/search')).toEqual(['GET /search?q=sequence+models']);
  expect(page.url()).toContain('#/?q=sequence+models');

  // Back from a paper shows the same list without a new request.
  await page.getByRole('link', { name: TITLE }).click();
  await expect(page.getByTestId('paper-page')).toBeVisible();
  await page.getByRole('link', { name: 'Back to results' }).click();
  await expect(page.getByTestId('paper').first()).toContainText(TITLE);
  expect(await asked(page, '/search')).toHaveLength(1);
  expect(await asked(page, '/paper')).toHaveLength(0);
});

test('a field of the catalogue, categories, years and sort are one request each', async ({ page }) => {
  await open(page);
  await page.getByRole('link', { name: 'Computer Science' }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('New in Computer Science');
  await page.getByRole('button', { name: /^Field/ }).click();
  const picker = page.getByRole('dialog', { name: 'Fields and categories' });
  // A whole field and its categories exclude each other.
  await expect(picker.getByRole('checkbox', { name: /All of Computer Science/ })).toBeChecked();
  await picker.getByRole('checkbox', { name: /Machine Learning/ }).check();
  await expect(picker.getByRole('checkbox', { name: /All of Computer Science/ })).not.toBeChecked();
  await picker.getByLabel(/Find a category/).fill('galaxies');
  await picker.getByRole('checkbox', { name: /Astrophysics of Galaxies/ }).check();
  await picker.getByRole('button', { name: 'Apply' }).click();
  await expect(page.getByRole('button', { name: /^Field 2 categories/ })).toBeVisible();
  await page.getByRole('button', { name: /^Years/ }).click();
  await page.getByLabel('From', { exact: true }).fill('2021');
  await page.getByRole('button', { name: 'Apply years' }).click();
  await expect(page.getByRole('button', { name: /^Years Since 2021/ })).toBeVisible();
  await expect(page.getByTestId('paper').first()).toBeVisible();
  expect(await asked(page, '/search')).toEqual([
    'GET /search?category=cs&sort=submitted',
    'GET /search?category=cs.LG%2Castro-ph.GA&sort=submitted',
    'GET /search?category=cs.LG%2Castro-ph.GA&from=2021&sort=submitted',
  ]);
});

test('more results, abstract, and a batch download', async ({ page }) => {
  await open(page, '#/?category=cs&sort=submitted', 'empty');
  await expect(page.getByTestId('paper')).toHaveCount(25);
  await page.getByRole('button', { name: 'Load more' }).click();
  await expect(page.getByTestId('paper')).toHaveCount(50);
  const first = page.getByTestId('paper').first();
  await first.getByRole('button', { name: /Show the whole abstract/ }).click();
  await expect(first.getByRole('button', { name: /Show less/ })).toHaveAttribute('aria-expanded', 'true');
  await expect(first).toContainText('n ≥ 2ᵏ');
  await first.getByRole('checkbox').check();
  await page.getByTestId('paper').nth(1).getByRole('checkbox').check();
  await page.getByTestId('batch').getByRole('button', { name: 'Download 2 papers' }).click();
  await expect(page.getByTestId('batch')).toHaveCount(0);
  await expect(first.getByRole('link', { name: /In the queue/ })).toBeVisible();
  const [request] = await mock(page, (world) => world.requests.filter((one) => one.path === '/jobs' && one.method === 'POST'));
  expect(request!.body!.items).toHaveLength(2);
});

test('one click downloads, and states show in the results', async ({ page }) => {
  await open(page, '#/?q=the');
  const row = page.getByTestId('paper').filter({ hasText: TITLE });
  await row.getByRole('button', { name: `Download ${TITLE}` }).click();
  await expect(row.getByRole('link', { name: /In the queue/ })).toBeVisible();
  const done = page.getByTestId('paper').filter({ hasText: 'Fewer Qubits' });
  await expect(done).toContainText('In your library');
  await expect(done.getByRole('link', { name: /^Read/ })).toBeVisible();
  await mock(page, (world) => world.change('2611.04127', { state: 'done' }));
  await expect(row.getByRole('link', { name: `Read ${TITLE}` })).toBeVisible();
});

test('a pasted id or link opens its paper; a typed one is offered', async ({ page }) => {
  await open(page);
  await paste(searchField(page), 'https://arxiv.org/pdf/1706.03762v7.pdf');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Attention Is All You Need');
  await open(page);
  await searchField(page).fill('cond-mat/0011267');
  await expect(page.getByText('Press Enter to open arXiv paper cond-mat/0011267.')).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Sandpiles on Trees');
  await open(page);
  await paste(searchField(page), 'https://physics.example.org/a/21.pdf');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Import');
  await expect(page.getByTestId('import-row')).toContainText('Ready from physics.example.org');
});

test('waiting explains itself and can stop', async ({ page }) => {
  await open(page, '#/?q=dark', 'slow');
  await expect(page.getByTestId('waiting')).toContainText('one question every 3 seconds');
  await page.getByRole('button', { name: 'Stop waiting' }).click();
  await expect(page.getByRole('heading', { name: 'You stopped this search' })).toBeVisible();
});

test('a failed search says when to try again', async ({ page }) => {
  await open(page, '#/?q=stars', 'source-limited');
  await expect(page.getByRole('alert')).toContainText('The source asks for a pause');
  await expect(page.getByRole('alert')).toContainText('Try again in 30 seconds.');
  // It repeats the search that failed, not the words in the field.
  await searchField(page).fill('something else');
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect.poll(() => asked(page, '/search')).toEqual(['GET /search?q=stars', 'GET /search?q=stars']);
});

test('recent searches stay in this browser', async ({ page }) => {
  await open(page, '#/?title=sandpiles');
  await expect(page.getByTestId('paper')).toHaveCount(1);
  await page.getByRole('navigation', { name: 'Main' }).first().getByRole('link', { name: 'Discover' }).click();
  await expect(page.getByTestId('recent').getByRole('link')).toHaveText(['Title: sandpiles']);
  await page.getByTestId('recent').getByRole('link').click();
  await expect(page.getByTestId('paper')).toHaveCount(1);
  await page.getByRole('navigation', { name: 'Main' }).first().getByRole('link', { name: 'Discover' }).click();
  await page.getByRole('button', { name: 'Remove the search Title: sandpiles' }).click();
  await expect(page.getByTestId('recent')).toHaveCount(0);
});

test('Scholar with a key: each result has its own next step', async ({ page }) => {
  await open(page, '#/?source=scholar&q=lines', 'empty');
  const rows = page.getByTestId('scholar-item');
  await expect(rows).toHaveCount(4);
  await expect(rows.first()).toContainText('Cited by 148.2K');
  await rows.nth(1).getByRole('button', { name: /^Download/ }).click();
  await expect(rows.nth(1).getByRole('link', { name: /In the queue/ })).toBeVisible();
  await rows.nth(3).getByRole('button', { name: /^Find/ }).click();
  await expect(rows.nth(3)).toContainText('arXiv has no paper with this title.');
  await rows.nth(2).getByRole('button', { name: /^Find/ }).click();
  await expect(page.getByTestId('paper-page')).toContainText('Fewer Qubits for the Same Surface Code');
});

test('Scholar without a key is a good path, not an error', async ({ page }) => {
  await open(page, '#/?source=scholar&q=sodium+lines&from=2010', 'no-key');
  const path = page.getByTestId('scholar-path');
  await expect(path.getByRole('link', { name: /Open this search/ })).toHaveAttribute('href', 'https://scholar.google.com/scholar?q=sodium+lines&as_ylo=2010');
  await expect(path.getByRole('link', { name: /Open this search/ })).toHaveAttribute('rel', 'noopener noreferrer');
  expect(await asked(page, '/scholar')).toEqual([]);
  await path.getByRole('link', { name: 'Add a SerpApi key' }).click();
  await expect(page.locator('#set-scholar')).toBeFocused();
});

test('a chosen paper that gets a job leaves the selection, also when it is cancelled later', async ({ page }) => {
  await open(page, '#/?q=the', 'empty');
  const row = page.getByTestId('paper').filter({ hasText: TITLE });
  await row.getByRole('checkbox').check();
  await page.getByTestId('paper').filter({ hasText: 'Fewer Qubits' }).getByRole('checkbox').check();
  await expect(page.getByTestId('batch')).toContainText('2 papers selected');
  await row.getByRole('button', { name: /^Download/ }).click();
  await expect(page.getByTestId('batch')).toContainText('1 paper selected');
  await expect(row.getByRole('checkbox')).not.toBeChecked();
  await mock(page, (world) => world.change('2611.04127', { state: 'cancelled' }));
  await expect(row.getByRole('button', { name: /^Download/ })).toBeVisible();
  await expect(page.getByTestId('batch')).toContainText('1 paper selected');
});

test('the searches that are left follow each Scholar answer', async ({ page }) => {
  await open(page, '#/?source=scholar&q=lines', 'empty');
  await expect(page.getByText('92 searches left in your plan.')).toBeVisible();
  await mock(page, (world) => world.hold('GET /scholar'));
  await page.getByRole('button', { name: 'Load more' }).click();
  await expect(page.getByRole('button', { name: 'Asking Google Scholar' })).toBeVisible();
  await mock(page, (world) => world.release('GET /scholar'));
  await expect(page.getByText('91 searches left in your plan.')).toBeVisible();
});
