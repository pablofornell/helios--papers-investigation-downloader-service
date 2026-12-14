export interface Toast {
  id: number;
  kind: 'ok' | 'error' | 'info';
  title: string;
  text?: string;
  action?: { label: string; href: string };
  /** A new toast with the same name takes the place of the old one. */
  name?: string;
}

class Toasts {
  items = $state<Toast[]>([]);
  /** Read by the live region in App.svelte. */
  announcement = $state('');
  /** Height of a bar at the bottom of the page. The toasts stay above it. */
  lift = $state(0);
  #next = 1;
  #timers = new Map<number, ReturnType<typeof setTimeout>>();

  show(toast: Omit<Toast, 'id'>, announce = true): void {
    const id = this.#next;
    this.#next += 1;
    this.items = [...this.items.slice(-3), { ...toast, id }];
    this.#timers.set(id, setTimeout(() => this.dismiss(id), toast.kind === 'error' ? 10_000 : 6000));
    if (announce) this.announce([toast.title, toast.text].filter(Boolean).join('. '));
  }

  /** Shows a toast in the place of the last one with this name. It does not speak. */
  replace(name: string, toast: Omit<Toast, 'id' | 'name'>): void {
    for (const old of this.items.filter((one) => one.name === name)) this.dismiss(old.id);
    this.show({ ...toast, name }, false);
  }

  /** Stops the countdown while the pointer or the keyboard is on a toast. */
  hold(id: number): void {
    clearTimeout(this.#timers.get(id));
  }

  release(id: number): void {
    this.hold(id);
    this.#timers.set(id, setTimeout(() => this.dismiss(id), 4000));
  }

  dismiss(id: number): void {
    this.hold(id);
    this.#timers.delete(id);
    this.items = this.items.filter((toast) => toast.id !== id);
  }

  announce(text: string): void {
    // A repeated text must change, or screen readers stay silent.
    this.announcement = this.announcement === text ? `${text} ` : text;
  }
}

export const toasts = new Toasts();
