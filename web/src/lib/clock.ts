/** The clock of the server can differ from the clock of this device. A countdown needs the difference. */
let offset = 0;

/** `Date` has whole seconds, so small differences are only rounding. */
export function noteServerTime(header: string | null): void {
  const time = header ? Date.parse(header) : NaN;
  if (Number.isNaN(time)) return;
  const difference = time + 500 - Date.now();
  offset = Math.abs(difference) < 2000 ? 0 : difference;
}

/** Seconds until a time of the server, never below 0. */
export function secondsUntil(iso: string | null, now = Date.now()): number {
  const time = iso ? Date.parse(iso) : NaN;
  return Number.isNaN(time) ? 0 : Math.max(0, Math.ceil((time - now - offset) / 1000));
}
