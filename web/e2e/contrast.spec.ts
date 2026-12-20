import { expect, test } from '@playwright/test';
import { open } from './helpers';

// [foreground, background, minimum]. 4.5 for text, 3 for controls and graphics.
const surfaces = ['bg', 'sunk', 'surface'];
const pairs: [string, string, number][] = [
  ...surfaces.flatMap((s): [string, string, number][] => [
    ['ink', s, 7],
    ['ink-2', s, 7],
    ['ink-3', s, 4.5],
    ['warn', s, 4.5],
    ['stamp-ink', s, 4.5],
    ['info', s, 4.5],
    ['ok', s, 4.5],
    ['danger', s, 4.5],
    ['stamp', s, 3],
    ['focus', s, 3],
    ['control', s, 3],
  ]),
  ['ink-2', 'raised', 4.5],
  ['ink-3', 'raised', 4.5],
  ['on-act', 'act', 7],
  ['on-act', 'act-hover', 7],
  ['on-danger', 'danger-solid', 4.5],
  ['on-danger', 'danger-solid-hover', 4.5],
  ['ink', 'warn-soft', 7],
  ['ink-2', 'warn-soft', 4.5],
  ['warn', 'warn-soft', 4.5],
  ['ink', 'stamp-soft', 7],
  ['stamp-ink', 'stamp-soft', 4.5],
  ['ink-2', 'danger-soft', 4.5],
  ['danger', 'danger-soft', 4.5],
  ['ink-2', 'info-soft', 4.5],
  ['info', 'info-soft', 4.5],
  ['ok', 'ok-soft', 4.5],
];

for (const theme of ['light', 'dark'] as const) {
  test(`token contrast in ${theme}, for every field of science`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme });
    await open(page);
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    const low = await page.evaluate(async (list) => {
      const { FIELDS } = (await import('/src/lib/arxiv.ts' as string)) as { FIELDS: { id: string; hue: number }[] };
      // A canvas turns every way to write a color into the pixels that the screen shows.
      const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
      const root = getComputedStyle(document.documentElement);
      const token = (name: string) => root.getPropertyValue(`--${name}`).trim();
      const luminance = (color: string) => {
        canvas.fillStyle = '#f0f';
        canvas.fillStyle = color;
        canvas.fillRect(0, 0, 1, 1);
        const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].map((value) => {
          const c = value / 255;
          return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
        });
        return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
      };
      const ratio = (one: string, two: string) => {
        const [a, b] = [luminance(one), luminance(two)].sort((x, y) => y - x);
        return (a! + 0.05) / (b! + 0.05);
      };
      const out: string[] = [];
      const check = (name: string, one: string, two: string, min: number) => {
        const value = ratio(one, two);
        if (!(value >= min)) out.push(`${name}: ${value.toFixed(2)} < ${min}`);
      };
      for (const [one, two, min] of list) check(`${one} on ${two}`, token(one), token(two), min);
      for (const { id, hue } of FIELDS) {
        const hued = (name: string) => `oklch(${token(`hue-${name}`)} ${hue})`;
        check(`${id} ink on band`, hued('ink'), hued('band'), 4.5);
        check(`${id} ink on bg`, hued('ink'), token('bg'), 4.5);
        check(`${id} bg on solid`, token('bg'), hued('solid'), 3);
        check(`${id} solid on bg`, hued('solid'), token('bg'), 3);
      }
      return out;
    }, pairs);
    expect(low).toEqual([]);
  });
}
