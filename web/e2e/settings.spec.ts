import { expect, test } from '@playwright/test';
import { holds, mock, open, testPath } from './helpers';

test('first run: choose, test, initialize and use a folder', async ({ page }) => {
  await open(page, '#/', 'first-run');
  await page.getByTestId('first-run').getByRole('link', { name: 'Set up the folder' }).click();
  await testPath(page, '/mnt/papers/');
  await expect(page.getByTestId('test-result')).toContainText('It is a network file system');
  await page.getByRole('button', { name: 'Initialize', exact: true }).click();
  const dialog = page.getByRole('alertdialog');
  await expect(dialog).toContainText('.pids-root');
  await dialog.getByRole('button', { name: 'Initialize folder' }).click();
  await page.getByRole('button', { name: 'Use this folder' }).click();
  await expect(page.getByText('This folder is in use')).toBeVisible();
  await expect(page.getByTestId('storage-status').first()).toContainText('1.2 TB free');
  await page.getByRole('navigation', { name: 'Main' }).first().getByRole('link', { name: 'Discover' }).click();
  await expect(page.getByTestId('first-run')).toHaveCount(0);
});

test('folder problems have a next step', async ({ page }) => {
  await open(page, '#/settings');
  await testPath(page, '/mnt/missing');
  await expect(page.getByTestId('test-result')).toContainText('The folder does not exist');
  await testPath(page, '/mnt/local');
  await expect(page.getByText('This folder is not on a network file system')).toBeVisible();
  await page.getByLabel('Folder path').fill('/etc');
  await page.getByRole('button', { name: 'Test', exact: true }).click();
  await expect(page.getByRole('alert').filter({ hasText: 'This path is not allowed' })).toBeVisible();
});

test('the SerpApi key is checked, saved and never kept in the page', async ({ page }) => {
  await open(page, '#/settings?section=scholar', 'no-key');
  const section = page.getByTestId('scholar-key');
  await section.getByLabel('SerpApi key', { exact: true }).fill('bad-secret');
  await section.getByRole('button', { name: 'Save key' }).click();
  await expect(section.getByRole('alert')).toContainText('SerpApi does not accept this key');
  await section.getByLabel('SerpApi key', { exact: true }).fill('good-secret-value');
  await section.getByRole('button', { name: 'Save key' }).click();
  await expect(section.getByTestId('key-state')).toContainText('Ready to search');
  await expect(section).toContainText('Searches left 250');
  expect(await holds(page, 'good-secret-value')).toBe(false);
  await section.getByRole('button', { name: 'Remove key' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove key' }).click();
  await expect(section.getByTestId('key-state')).toContainText('No key');
});

test('theme and sign out', async ({ page }) => {
  await open(page, '#/settings');
  await page.getByRole('radio', { name: /^Dark/ }).check();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await expect(page.getByText('Version 0.1.0')).toBeVisible();
  await page.getByRole('main').getByRole('button', { name: 'Sign out' }).click();
  await expect(page.getByText('You are signed out.')).toBeVisible();
});

test('sign in: wrong password, limit, and a session that ends', async ({ page }) => {
  await open(page, '#/library', 'login');
  await expect(page.getByLabel('Password', { exact: true })).toBeFocused();
  await page.keyboard.type('nope');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toHaveText('That password is not correct.');
  await page.getByLabel('Password', { exact: true }).fill('catalogue');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Library');

  await page.evaluate(() => sessionStorage.clear());
  await open(page, '', 'login-limited');
  await page.getByLabel('Password', { exact: true }).fill('x');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toContainText('Wait 42 seconds');

  await open(page, '#/', 'expired');
  await page.waitForTimeout(700);
  await mock(page, () => fetch);
  await page.getByRole('navigation', { name: 'Main' }).first().getByRole('link', { name: 'Settings' }).click();
  await expect(page.getByText('Your session ended')).toBeVisible();
});
