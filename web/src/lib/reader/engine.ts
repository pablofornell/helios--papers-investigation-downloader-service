// PDF.js for papers from strangers: no scripts, no forms, and links only to http and https.
// `pdf.mjs` first: the viewer takes the library from `globalThis.pdfjsLib`, which that module sets.
import { AnnotationMode, getDocument, GlobalWorkerOptions, type PDFDocumentLoadingTask, type PDFDocumentProxy } from 'pdfjs-dist/legacy/build/pdf.mjs';
import { EventBus, FindState, LinkTarget, PDFFindController, PDFLinkService, PDFViewer } from 'pdfjs-dist/legacy/web/pdf_viewer.mjs';
import workerUrl from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url';
import { safeUrl } from '../paperref';
import { S } from '../strings';
import { helpSelection } from './select';

GlobalWorkerOptions.workerSrc = workerUrl;

/* Character maps, fonts and decoders that some papers need. They come from our own server, and only when needed. */
const FILES: Record<string, Record<string, string>> = {
  cMapUrl: import.meta.glob<string>('../../../node_modules/pdfjs-dist/cmaps/*.bcmap', { query: '?url&no-inline', import: 'default', eager: true }),
  standardFontDataUrl: import.meta.glob<string>('../../../node_modules/pdfjs-dist/standard_fonts/*.{pfb,ttf}', { query: '?url&no-inline', import: 'default', eager: true }),
  wasmUrl: import.meta.glob<string>('../../../node_modules/pdfjs-dist/wasm/{openjpeg,jbig2,qcms_bg}.wasm', { query: '?url&no-inline', import: 'default', eager: true }),
};
const BY_NAME = Object.fromEntries(
  Object.entries(FILES).map(([kind, files]) => [kind, new Map(Object.entries(files).map(([path, url]) => [path.slice(path.lastIndexOf('/') + 1), url]))]),
);

class OwnFiles {
  async fetch({ kind, filename }: { kind: string; filename: string }): Promise<Uint8Array> {
    const url = BY_NAME[kind]?.get(filename);
    const response = url ? await fetch(url) : null;
    if (!response?.ok) throw new Error(`Unable to load ${filename}`);
    return new Uint8Array(await response.arrayBuffer());
  }
}

/** The viewer wants a translator. The few texts that it would make have no use here. */
const noWords = {
  getLanguage: () => 'en-us',
  getDirection: () => 'ltr',
  get: async () => null,
  translate: async () => {},
  translateOnce: async () => {},
  destroy: async () => {},
  pause: () => {},
  resume: () => {},
};

/** A place in the document that survives a change of the zoom. */
export interface Spot {
  page: number;
  top: number;
  scale: number;
}

class SafeLinks extends PDFLinkService {
  onjump: (from: Spot) => void = () => {};

  override addLinkAttributes(link: HTMLAnchorElement, url: string): void {
    const safe = safeUrl(url);
    if (!safe) {
      link.removeAttribute('href');
      link.title = S.reader.blocked;
      return;
    }
    super.addLinkAttributes(link, safe);
    link.title = safe;
  }

  /** A click on a citation or a section. The reader can offer the way back. */
  override async goToDestination(dest: string | unknown[]): Promise<void> {
    const from = spotOf(this.pdfViewer as PDFViewer);
    await super.goToDestination(dest as never);
    this.onjump(from);
  }
}

const spotOf = (viewer: PDFViewer): Spot => ({ page: viewer.currentPageNumber, top: viewer.container.scrollTop, scale: viewer.currentScale });

export interface OutlineItem {
  id: number;
  title: string;
  dest: string | unknown[];
  level: number;
}

export interface ReaderEvents {
  onprogress(part: number | null): void;
  onready(pages: number): void;
  onpage(page: number): void;
  onscale(scale: number): void;
  onfind(result: { at: number; total: number; state: 'found' | 'none' | 'searching' }): void;
  onjump(from: Spot): void;
}

export type Failure = 'damaged' | 'gone' | 'storage' | 'signed_out' | 'offline';

function failureOf(error: unknown): Failure {
  const { name, status } = error as { name?: string; status?: number };
  if (status === 404) return 'gone';
  if (status === 503) return 'storage';
  if (status === 401) return 'signed_out';
  return name === 'UnknownErrorException' || name === 'TypeError' || status ? 'offline' : 'damaged';
}

const MAX_OUTLINE = 800;

export class Engine {
  readonly viewer: PDFViewer;
  readonly #bus = new EventBus();
  readonly #links: SafeLinks;
  readonly #abort = new AbortController();
  #task: PDFDocumentLoadingTask | null = null;
  #doc: PDFDocumentProxy | null = null;
  #query = '';
  #matchCase = false;

  constructor(
    readonly container: HTMLDivElement,
    readonly on: ReaderEvents,
  ) {
    const links = new SafeLinks({ eventBus: this.#bus, externalLinkTarget: LinkTarget.BLANK, externalLinkRel: 'noopener noreferrer', ignoreDestinationZoom: true });
    links.onjump = (from) => on.onjump(from);
    this.#links = links;
    const findController = new PDFFindController({ linkService: links, eventBus: this.#bus });
    this.viewer = new PDFViewer({
      container,
      eventBus: this.#bus,
      linkService: links,
      findController,
      annotationMode: AnnotationMode.ENABLE,
      annotationEditorMode: -1,
      enableAutoLinking: false,
      enableSelectionRendering: false,
      removePageBorders: true,
      l10n: noWords as never,
      // The types of 6.5 do not know this option.
      ...({ abortSignal: this.#abort.signal } as object),
    });
    links.setViewer(this.viewer);

    this.#bus.on('pagechanging', ({ pageNumber }: { pageNumber: number }) => on.onpage(pageNumber));
    this.#bus.on('scalechanging', ({ scale }: { scale: number }) => on.onscale(scale));
    const tell = ({ state, matchesCount }: { state?: number; matchesCount: { current: number; total: number } }) => {
      const { current, total } = matchesCount;
      on.onfind({ at: current, total, state: total ? 'found' : state === FindState.NOT_FOUND ? 'none' : 'searching' });
    };
    this.#bus.on('updatefindcontrolstate', tell);
    this.#bus.on('updatefindmatchescount', tell);

    const { signal } = this.#abort;
    helpSelection(container, signal);
    container.addEventListener('wheel', this.#onwheel, { passive: false, signal });
    const resize = new ResizeObserver(() => {
      // "Fit the width" stays true when the window changes.
      const value = this.viewer.currentScaleValue;
      if (this.#doc && value && Number.isNaN(Number(value))) this.viewer.currentScaleValue = value;
      this.viewer.update();
    });
    resize.observe(container);
    signal.addEventListener('abort', () => resize.disconnect());
  }

  async open(url: string, page: number): Promise<void> {
    const task = getDocument({
      url,
      BinaryDataFactory: OwnFiles as never,
      useWorkerFetch: false,
      // Not addresses: the factory above looks only at the file name.
      cMapUrl: 'own/',
      standardFontDataUrl: 'own/',
      wasmUrl: 'own/',
      // Everything in one worker. The second one brings nothing for papers and is new in old WebKit versions.
      disableWorkerRendering: true,
      enableXfa: false,
      // Papers without their fonts look the same on each computer.
      useSystemFonts: false,
    } as Parameters<typeof getDocument>[0]);
    this.#task = task;
    task.onProgress = ({ loaded, total }: { loaded: number; total: number }) => this.on.onprogress(total ? Math.min(1, loaded / total) : null);
    let doc: PDFDocumentProxy;
    try {
      doc = await task.promise;
    } catch (error) {
      if (this.#abort.signal.aborted) return;
      throw Object.assign(new Error(String((error as Error)?.message ?? error)), { failure: failureOf(error) });
    }
    if (this.#abort.signal.aborted) return;
    this.#doc = doc;
    this.#bus.on(
      'pagesinit',
      () => {
        this.viewer.currentScaleValue = 'auto';
        if (page > 1 && page <= doc.numPages) this.viewer.currentPageNumber = page;
        for (let i = 0; i < doc.numPages; i += 1) {
          const div = (this.viewer.getPageView(i) as { div?: HTMLElement } | undefined)?.div;
          div?.setAttribute('aria-label', S.reader.pageName(i + 1));
        }
        this.on.onready(doc.numPages);
        this.on.onpage(this.viewer.currentPageNumber);
      },
      { once: true } as never,
    );
    this.viewer.setDocument(doc);
    this.#links.setDocument(doc, null);
  }

  async outline(): Promise<OutlineItem[]> {
    const tree = (await this.#doc?.getOutline().catch(() => null)) ?? [];
    const list: OutlineItem[] = [];
    const walk = (items: typeof tree, level: number) => {
      for (const item of items) {
        if (list.length >= MAX_OUTLINE) return;
        // An entry that goes to an address is not a part of the contents.
        if (item.dest) list.push({ id: list.length, title: item.title.trim() || '…', dest: item.dest as string | unknown[], level });
        if (level < 4) walk(item.items, level + 1);
      }
    };
    walk(tree, 0);
    return list;
  }

  go(dest: string | unknown[]): void {
    void this.#links.goToDestination(dest);
  }

  set page(page: number) {
    if (this.#doc && page >= 1 && page <= this.#doc.numPages) this.viewer.currentPageNumber = page;
  }

  back({ top, scale }: Spot): void {
    this.container.scrollTop = (top * this.viewer.currentScale) / scale;
  }

  zoom(steps: 1 | -1): void {
    this.viewer.updateScale({ steps });
  }

  fit(to: 'page-width' | 'page-fit' | 'auto'): void {
    this.viewer.currentScaleValue = to;
  }

  find(query: string, matchCase: boolean, direction: 'first' | 'next' | 'previous' = 'first'): void {
    const same = query === this.#query && matchCase === this.#matchCase;
    this.#query = query;
    this.#matchCase = matchCase;
    this.#bus.dispatch('find', {
      source: this,
      type: direction === 'first' || !same ? '' : 'again',
      query,
      caseSensitive: matchCase,
      entireWord: false,
      highlightAll: true,
      findPrevious: direction === 'previous',
      matchDiacritics: false,
    });
  }

  endFind(): void {
    this.#query = '';
    this.#bus.dispatch('findbarclose', { source: this });
  }

  /** Ctrl and the wheel, or two fingers on a touch pad. The point under the pointer stays in place. */
  #wheel = 0;
  #onwheel = (event: WheelEvent) => {
    if (!event.ctrlKey && !event.metaKey) return;
    event.preventDefault();
    this.#wheel += event.deltaMode === 0 ? event.deltaY : event.deltaY * 30;
    const factor = Math.exp(-this.#wheel / 300);
    if (Math.abs(factor - 1) < 0.02) return;
    this.#wheel = 0;
    this.viewer.updateScale({ scaleFactor: factor, origin: [event.clientX, event.clientY], drawingDelay: 300 });
  };

  destroy(): void {
    this.#abort.abort();
    try {
      this.viewer.setDocument(null as never);
      this.#links.setDocument(null);
    } catch {
      // It was not complete yet.
    }
    this.viewer.cleanup();
    void this.#task?.destroy();
  }
}
