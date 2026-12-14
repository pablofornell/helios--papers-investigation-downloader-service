import { expect, type Locator, type Page } from '@playwright/test';

export const TITLE = 'Reading Backwards: Memory Order in Long Sequence Models';
export const ATTENTION = 'Attention Is All You Need';

export async function open(page: Page, hash = '#/', scenario = 'default', freeze = true): Promise<void> {
  await page.goto(`/?scenario=${scenario}${freeze ? '&freeze=1' : ''}${hash}`);
}

/** To another page of the same world: no load, so the mock keeps its state. */
export async function go(page: Page, hash: string): Promise<void> {
  await page.evaluate((hash) => (location.hash = hash), hash);
}

export async function testPath(page: Page, path: string): Promise<void> {
  await page.getByLabel('Folder path').fill(path);
  await page.getByRole('button', { name: 'Test', exact: true }).click();
  await expect(page.getByTestId('test-result')).toBeVisible();
}

export const overflow = (page: Page): Promise<number> => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);

export const searchField = (page: Page): Locator => page.getByRole('textbox', { name: /Search arXiv|Search Google Scholar/ });

/** The handle that the mock gives to tests. */
export interface World {
  restore(): void;
  drop(): void;
  change(id: string, patch: { state?: string; done_bytes?: number; wait_reason?: string | null }): void;
  idOf(arxivId: string | null): string;
  streams(): { open: number; opened: number };
  requests: { method: string; path: string; query?: string; body: Record<string, unknown> | null }[];
  hold(request: string): void;
  release(request: string): void;
  fail(request: string, after?: number): void;
}

export async function mock<T>(page: Page, use: (world: World) => T): Promise<T> {
  // The page loads the mock after its own code.
  await page.waitForFunction('window.__mock !== undefined');
  return page.evaluate(`(${use})(window.__mock)`) as Promise<T>;
}

/** What the page asked the server, as "GET /search?q=x". */
export const asked = async (page: Page, path: string): Promise<string[]> =>
  (await mock(page, (world) => world.requests)).filter((one) => one.path === path).map((one) => `${one.method} ${one.path}${one.query ?? ''}`);

/** Pastes as a user does: the page decides what to do with the text. */
export async function paste(field: Locator, text: string): Promise<void> {
  await field.focus();
  await field.evaluate((element, text) => {
    const data = new DataTransfer();
    data.setData('text/plain', text);
    element.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
  }, text);
}

/** The text is in the page, in the value of a field, or in the storage of the browser. `content()` has no field values. */
export async function holds(page: Page, text: string): Promise<boolean> {
  return page.evaluate((text) => {
    const fields = [...document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>('input, textarea, select')];
    const all = [document.documentElement.outerHTML, ...fields.map((field) => field.value), JSON.stringify([{ ...localStorage }, { ...sessionStorage }])];
    return all.some((one) => one.includes(text));
  }, text);
}
