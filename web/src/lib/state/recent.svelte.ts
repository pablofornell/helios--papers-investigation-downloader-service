// Searches that this browser remembers. They never go to the server.
const KEY = 'pids.recent';
const MAX = 8;

/** `target` is the address, `#/?q=…`. */
export interface Recent {
  target: string;
  label: string;
}

function read(): Recent[] {
  try {
    const list: unknown = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    if (!Array.isArray(list)) return [];
    return list
      .filter((one): one is Recent => typeof one?.target === 'string' && one.target.startsWith('#/') && typeof one.label === 'string')
      .slice(0, MAX);
  } catch {
    return [];
  }
}

class RecentSearches {
  items = $state.raw<Recent[]>(read());

  add(entry: Recent): void {
    this.#save([entry, ...this.items.filter((one) => one.target !== entry.target)].slice(0, MAX));
  }
  remove(target: string): void {
    this.#save(this.items.filter((one) => one.target !== target));
  }
  clear(): void {
    this.#save([]);
  }
  #save(items: Recent[]): void {
    this.items = items;
    try {
      localStorage.setItem(KEY, JSON.stringify(items));
    } catch {
      // The list still works until the page closes.
    }
  }
}

export const recent = new RecentSearches();
