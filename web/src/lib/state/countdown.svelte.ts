import { secondsUntil } from '../clock';

/** Seconds until a time of the server, kept current. Call it while a component starts. */
export function countdown(iso: () => string | null): { readonly seconds: number } {
  let seconds = $state(secondsUntil(iso()));
  $effect(() => {
    const target = iso();
    seconds = secondsUntil(target);
    if (!target) return;
    const timer = setInterval(() => {
      seconds = secondsUntil(target);
      if (seconds <= 0) clearInterval(timer);
    }, 250);
    return () => clearInterval(timer);
  });
  return {
    get seconds() {
      return seconds;
    },
  };
}
