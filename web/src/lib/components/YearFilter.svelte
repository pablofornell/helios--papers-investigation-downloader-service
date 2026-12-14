<script lang="ts">
  import { S } from '../strings';
  import Popover from './Popover.svelte';

  let { from, to, onchange }: { from: string; to: string; onchange: (from: string, to: string) => void } = $props();

  const now = new Date().getFullYear();
  const presets = [
    { label: S.years.any, from: '', to: '' },
    { label: S.years.thisYear, from: String(now), to: '' },
    { label: S.years.last(5), from: String(now - 4), to: '' },
    { label: S.years.last(10), from: String(now - 9), to: '' },
  ];
  const text = $derived(from && to ? (from === to ? from : S.years.range(from, to)) : from ? S.years.since(from) : to ? S.years.until(to) : S.years.any);

  let first = $state('');
  let last = $state('');
  let problem = $state('');
  $effect(() => {
    first = from;
    last = to;
    problem = '';
  });

  const good = (value: string) => !value || (/^\d{4}$/.test(value) && Number(value) >= 1900 && Number(value) <= now + 1);

  function apply(event: SubmitEvent, close: () => void) {
    event.preventDefault();
    const [a, b] = [first.trim(), last.trim()];
    if (!good(a) || !good(b)) {
      problem = S.years.invalid;
      return;
    }
    close();
    // Written the wrong way around, the meaning is still clear.
    if (a && b && a > b) onchange(b, a);
    else onchange(a, b);
  }
</script>

<Popover label={S.years.label} value={text} active={Boolean(from || to)}>
  {#snippet children(close)}
    <div class="grid grid-cols-2 gap-1.5">
      {#each presets as preset (preset.label)}
        <button type="button" class="btn btn-sm" aria-pressed={preset.from === from && preset.to === to} onclick={() => { close(); onchange(preset.from, preset.to); }}>{preset.label}</button>
      {/each}
    </div>
    <form class="mt-3 border-t border-line pt-3" onsubmit={(event) => apply(event, close)} novalidate>
      <div class="grid grid-cols-2 gap-2">
        <label class="text-sm font-medium">{S.years.from}<input class="input nums mt-1" inputmode="numeric" maxlength="4" placeholder="1991" bind:value={first} /></label>
        <label class="text-sm font-medium">{S.years.to}<input class="input nums mt-1" inputmode="numeric" maxlength="4" placeholder={String(now)} bind:value={last} /></label>
      </div>
      {#if problem}<p class="mt-2 text-sm text-danger" role="alert">{problem}</p>{/if}
      <button type="submit" class="btn btn-primary mt-3 w-full">{S.years.apply}</button>
    </form>
  {/snippet}
</Popover>
