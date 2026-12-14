// The page where the user stopped, for each paper, in this browser only.
import { stableKey } from './signature';

const KEY = 'pids.reading';
const MAX = 400;

export interface Place {
  page: number;
  pages: number;
  at: number;
}

function all(): Record<string, Place> {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    return value && typeof value === 'object' && !Array.isArray(value) ? (value as Record<string, Place>) : {};
  } catch {
    return {};
  }
}

const good = (place: Place | undefined): place is Place =>
  Boolean(place && Number.isInteger(place.page) && place.page > 0 && Number.isInteger(place.pages));

export function placeOf(key: string): Place | null {
  const place = all()[stableKey(key)];
  return good(place) ? place : null;
}

/** All places at once, for a list. */
export const places = (): Record<string, Place> => all();

export function savePlace(key: string, page: number, pages: number): void {
  const list = { ...all(), [stableKey(key)]: { page, pages, at: Date.now() } };
  const keys = Object.keys(list);
  if (keys.length > MAX) {
    keys.sort((a, b) => list[a]!.at - list[b]!.at);
    for (const old of keys.slice(0, keys.length - MAX)) delete list[old];
  }
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    // Reading works without it.
  }
}
