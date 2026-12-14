// The text of a page is a set of loose boxes over a picture. Browsers guess badly which text a drag means when it
// starts beside the text. WebKit even selects from page 1. So a drag from a margin is done here, from the nearest text.

interface Point {
  node: Node;
  offset: number;
}

interface Box {
  span: HTMLElement;
  left: number;
  right: number;
  top: number;
  bottom: number;
}

type CaretDocument = Document & {
  caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null;
  caretRangeFromPoint?: (x: number, y: number) => Range | null;
};

function caretAt(x: number, y: number): Point | null {
  const doc = document as CaretDocument;
  const position = doc.caretPositionFromPoint?.(x, y);
  if (position) return { node: position.offsetNode, offset: position.offset };
  const range = doc.caretRangeFromPoint?.(x, y);
  return range ? { node: range.startContainer, offset: range.startOffset } : null;
}

/** The caret in a box, also when something else lies above that point. */
function caretIn(box: Box, x: number): Point {
  const inside = Math.min(box.right - 0.5, Math.max(box.left + 0.5, x));
  const found = caretAt(inside, (box.top + box.bottom) / 2);
  if (found && found.node.nodeType === Node.TEXT_NODE && box.span.contains(found.node)) return found;
  const walker = document.createTreeWalker(box.span, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  while (walker.nextNode()) nodes.push(walker.currentNode as Text);
  const length = nodes.reduce((sum, node) => sum + node.length, 0);
  let left = Math.round(((inside - box.left) / Math.max(1, box.right - box.left)) * length);
  for (const node of nodes) {
    if (left <= node.length) return { node, offset: left };
    left -= node.length;
  }
  return { node: box.span, offset: 0 };
}

const isText = (target: Element | null): boolean => Boolean(target?.closest('.textLayer span:not(.markedContent)'));

export function helpSelection(container: HTMLElement, signal: AbortSignal): void {
  let boxes: Box[] = [];
  let measuredAt = 0;
  let scrolled = 0;

  function measure(): void {
    const view = container.getBoundingClientRect();
    boxes = [];
    for (const layer of container.querySelectorAll('.textLayer')) {
      const page = layer.getBoundingClientRect();
      if (page.bottom < view.top - page.height / 2 || page.top > view.bottom + page.height / 2) continue;
      for (const span of layer.querySelectorAll<HTMLElement>('span:not(.markedContent, .highlight)')) {
        if (!span.textContent?.trim()) continue;
        const { left, right, top, bottom } = span.getBoundingClientRect();
        boxes.push({ span, left, right, top, bottom });
      }
    }
    measuredAt = performance.now();
    scrolled = container.scrollTop;
  }

  function nearest(x: number, y: number): Box | null {
    if (container.scrollTop !== scrolled || performance.now() - measuredAt > 400) measure();
    let best: Box | null = null;
    let least = Infinity;
    for (const box of boxes) {
      const dx = Math.max(box.left - x, 0, x - box.right);
      const dy = Math.max(box.top - y, 0, y - box.bottom);
      // The same line counts more than the same column.
      const distance = dx * dx + dy * dy * 16;
      if (distance < least) {
        least = distance;
        best = box;
      }
    }
    return best;
  }

  const pointAt = (x: number, y: number): Point | null => {
    const box = nearest(x, y);
    return box && caretIn(box, x);
  };

  function dragFromMargin(down: MouseEvent): void {
    measure();
    const anchor = pointAt(down.clientX, down.clientY);
    const selection = getSelection();
    if (!anchor || !selection) return;
    down.preventDefault();
    container.focus({ preventScroll: true });
    selection.removeAllRanges();
    let [x, y] = [down.clientX, down.clientY];
    let moved = false;
    const extend = () => {
      const focus = pointAt(x, y);
      if (focus) selection.setBaseAndExtent(anchor.node, anchor.offset, focus.node, focus.offset);
    };
    const edges = setInterval(() => {
      if (!moved) return;
      const view = container.getBoundingClientRect();
      const by = y > view.bottom - 24 ? y - view.bottom + 24 : y < view.top + 24 ? y - view.top - 24 : 0;
      if (!by) return;
      container.scrollTop += Math.max(-40, Math.min(40, by / 2));
      extend();
    }, 30);
    const drag = new AbortController();
    const end = () => {
      clearInterval(edges);
      drag.abort();
    };
    const options = { signal: AbortSignal.any ? AbortSignal.any([drag.signal, signal]) : drag.signal };
    window.addEventListener(
      'mousemove',
      (move) => {
        if (!(move.buttons & 1)) return end();
        [x, y] = [move.clientX, move.clientY];
        moved ||= Math.hypot(x - down.clientX, y - down.clientY) > 3;
        if (moved) extend();
      },
      options,
    );
    window.addEventListener('mouseup', end, options);
    window.addEventListener('blur', end, options);
  }

  /** With a display scale over 100 %, Chromium can start a drag at two places at once and then selects nothing. */
  function repairStart(down: MouseEvent): void {
    const pressed = caretAt(down.clientX, down.clientY);
    window.addEventListener(
      'mousemove',
      () => {
        const selection = getSelection();
        if (!pressed || !selection?.isCollapsed || !selection.anchorNode || pressed.node.nodeType !== Node.TEXT_NODE || !container.contains(pressed.node)) return;
        if (selection.anchorNode !== pressed.node || selection.anchorOffset !== pressed.offset) selection.collapse(pressed.node, pressed.offset);
      },
      { once: true, signal },
    );
  }

  container.addEventListener(
    'mousedown',
    (event) => {
      const target = event.target as Element;
      if (event.button !== 0 || event.detail > 1 || event.shiftKey || event.ctrlKey || event.metaKey) return;
      if (target.closest('.annotationLayer section')) return;
      // The scroll bar belongs to the container itself.
      if (target === container) return;
      if (isText(target)) repairStart(event);
      else dragFromMargin(event);
    },
    { signal },
  );
}
