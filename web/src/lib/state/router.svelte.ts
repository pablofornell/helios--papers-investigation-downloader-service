import { tick } from 'svelte';

// Hash routes work behind any static file server and need no server fallback.
export type Route =
  | { name: 'discover'; params: URLSearchParams }
  /** A paper on arXiv: `#/paper/1706.03762v7` or `#/paper/cond-mat/0011267`. */
  | { name: 'paper'; ref: string; params: URLSearchParams }
  | { name: 'import'; params: URLSearchParams }
  | { name: 'downloads'; params: URLSearchParams }
  | { name: 'library'; params: URLSearchParams }
  /** The paper of one job. It also works for papers that are not on arXiv. */
  | { name: 'job'; job: string; params: URLSearchParams }
  | { name: 'read'; job: string; params: URLSearchParams }
  | { name: 'settings'; params: URLSearchParams }
  | { name: 'not_found'; params: URLSearchParams };

function decode(part: string): string {
  try {
    return decodeURIComponent(part);
  } catch {
    return part;
  }
}

function parse(hash: string): Route {
  const raw = hash.replace(/^#/, '') || '/';
  const cut = raw.indexOf('?');
  const path = cut < 0 ? raw : raw.slice(0, cut);
  const params = new URLSearchParams(cut < 0 ? '' : raw.slice(cut + 1));
  const parts = path.split('/').filter(Boolean).map(decode);
  const [name] = parts;
  if (!name) return { name: 'discover', params };
  if (name === 'paper' && (parts.length === 2 || parts.length === 3)) return { name, ref: parts.slice(1).join('/'), params };
  if (name === 'library' && parts.length === 2) return { name: 'job', job: parts[1]!, params };
  if (name === 'library' && parts.length === 3 && parts[2] === 'read') return { name: 'read', job: parts[1]!, params };
  if (parts.length === 1 && (name === 'import' || name === 'downloads' || name === 'library' || name === 'settings')) return { name, params };
  return { name: 'not_found', params };
}

type Params = Record<string, string | null | undefined>;

function buildQuery(params?: Params): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params ?? {})) if (value) search.set(key, value);
  const text = search.toString();
  return text ? `?${text}` : '';
}

export const href = {
  /** The parameters are the search: see `readSearch`. */
  discover: (params?: Params) => `#/${buildQuery(params)}`,
  /** All papers of one author. The quotes keep the name together. */
  author: (name: string) => `#/${buildQuery({ author: `"${name.replaceAll('"', '')}"`, sort: 'submitted' })}`,
  paper: (ref: string) => `#/paper/${ref.split('/').map(encodeURIComponent).join('/')}`,
  import: (params?: Params) => `#/import${buildQuery(params)}`,
  /** With a job id, the page shows that job and moves the focus to it. */
  downloads: (job?: string) => `#/downloads${buildQuery({ job })}`,
  library: (params?: Params) => `#/library${buildQuery(params)}`,
  job: (job: string) => `#/library/${encodeURIComponent(job)}`,
  read: (job: string) => `#/library/${encodeURIComponent(job)}/read`,
  settings: (section?: 'scholar') => `#/settings${buildQuery({ section })}`,
};

/** Two addresses of one page differ only in their parameters. */
const pageOf = (route: Route): string =>
  [route.name, 'ref' in route ? route.ref : '', 'job' in route ? route.job : ''].join(' ');

class Router {
  route = $state.raw<Route>(parse(location.hash));
  #key = location.hash;
  #scroll = new Map<string, number>();
  #viaLink = false;

  constructor() {
    history.scrollRestoration = 'manual';
    window.addEventListener('hashchange', () => void this.#sync());
  }

  /** Replaces the address without a history entry, for example while the user types. */
  replace(target: string): void {
    if (target === location.hash) return;
    history.replaceState(history.state, '', location.pathname + location.search + target);
    this.#key = target;
    this.route = parse(target);
  }

  go(target: string): void {
    this.#viaLink = true;
    if (target === location.hash) return;
    location.hash = target;
  }

  /** Links call this, so a new visit starts at the top and Back returns to the old place. */
  markLink(): void {
    this.#viaLink = true;
  }

  async #sync(): Promise<void> {
    const previous = this.route;
    this.#scroll.set(this.#key, window.scrollY);
    this.#key = location.hash;
    this.route = parse(location.hash);
    const restore = this.#viaLink ? 0 : (this.#scroll.get(this.#key) ?? 0);
    this.#viaLink = false;
    await tick();
    if (pageOf(previous) === pageOf(this.route)) {
      // Another search on the same page starts at its top. Filters of the library keep the place.
      if (this.route.name === 'discover') window.scrollTo(0, restore);
      return;
    }
    window.scrollTo(0, restore);
    // Screen readers then start at the new page, not at the link in the old one.
    document.querySelector<HTMLElement>('main h1')?.focus({ preventScroll: true });
  }
}

export const router = new Router();

document.addEventListener('click', (event) => {
  const link = (event.target as Element | null)?.closest?.('a[href^="#/"]');
  if (link && link.getAttribute('href') !== location.hash && !event.metaKey && !event.ctrlKey && !event.shiftKey) router.markLink();
});
