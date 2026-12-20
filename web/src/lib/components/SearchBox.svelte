<script lang="ts">
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import CornerDownLeft from '@lucide/svelte/icons/corner-down-left';
  import Search from '@lucide/svelte/icons/search';
  import X from '@lucide/svelte/icons/x';
  import type { Snippet } from 'svelte';
  import { parseInput } from '../paperref';
  import { href, router } from '../state/router.svelte';
  import { SCOPES, type Scope } from '../state/search.svelte';
  import { S } from '../strings';

  // The one strong search field. A pasted id or link opens its paper at once; a typed one is offered.
  let {
    text = $bindable(),
    scope = $bindable('q'),
    source,
    submitLabel = S.discover.submit,
    onsubmit,
    filters,
  }: {
    text: string;
    scope?: Scope;
    source: 'arxiv' | 'scholar';
    submitLabel?: string;
    onsubmit: () => void;
    filters: Snippet;
  } = $props();

  let input: HTMLInputElement;
  const parsed = $derived(parseInput(text));
  const target = $derived(parsed.kind === 'arxiv' ? href.paper(parsed.ref) : parsed.kind === 'pdf' ? href.import({ text: parsed.url }) : null);
  const offer = $derived(parsed.kind === 'arxiv' ? S.discover.openPaper(parsed.ref) : parsed.kind === 'pdf' ? S.discover.openPdf(parsed.host) : '');

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (target) router.go(target);
    else onsubmit();
  }

  function onpaste(event: ClipboardEvent) {
    const pasted = event.clipboardData?.getData('text') ?? '';
    const found = parseInput(pasted);
    // Only when the field holds nothing else. A paste into other words is a search.
    const all = input.selectionStart === 0 && input.selectionEnd === text.length;
    if (found.kind === 'text' || !(all || !text.trim())) return;
    event.preventDefault();
    text = '';
    router.go(found.kind === 'arxiv' ? href.paper(found.ref) : href.import({ text: found.url }));
  }

  function onkeydown(event: KeyboardEvent) {
    const element = event.target as HTMLElement;
    if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey || element.closest('input, textarea, select, dialog, [contenteditable]')) return;
    event.preventDefault();
    input.focus();
    input.select();
  }
</script>

<svelte:window {onkeydown} />

<form class="box relative z-10 rounded-card border border-control bg-surface shadow-card" role="search" onsubmit={submit}>
  <div class="flex items-center">
    {#if source === 'arxiv'}
      <label class="relative hidden shrink-0 items-center self-stretch border-r border-line sm:flex">
        <span class="sr-only">{S.discover.scope}</span>
        <select bind:value={scope} class="h-full cursor-pointer appearance-none rounded-l-card bg-transparent pr-8 pl-4 text-sm font-medium text-ink-2 hover:text-ink">
          {#each SCOPES as one (one)}<option value={one}>{S.discover.scopes[one]}</option>{/each}
        </select>
        <ChevronDown size={15} class="pointer-events-none absolute right-3 text-ink-3" aria-hidden="true" />
      </label>
    {/if}
    <Search size={19} class={['ml-4 shrink-0 text-ink-3', source === 'arxiv' && 'sm:hidden']} aria-hidden="true" />
    <input
      bind:this={input}
      bind:value={text}
      {onpaste}
      type="text"
      enterkeyhint="search"
      maxlength={300}
      class="h-14 w-full min-w-0 bg-transparent px-3 text-[1.0625rem] outline-none sm:px-4"
      placeholder={S.discover.placeholder[source]}
      aria-label={S.discover.searchLabel[source]}
      aria-describedby="search-offer"
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
    />
    {#if text}<button type="button" class="btn btn-ghost btn-icon" aria-label={S.discover.clear} onclick={() => { text = ''; input.focus(); }}><X size={17} aria-hidden="true" /></button>{/if}
    <button type="submit" class="btn btn-primary m-2 ml-1 min-h-10 shrink-0 max-sm:w-10 max-sm:px-0 sm:px-4">
      {#if target}<span class="max-sm:sr-only">{S.discover.open}</span><ArrowRight size={17} aria-hidden="true" />{:else}<Search size={17} aria-hidden="true" /><span class="max-sm:sr-only">{submitLabel}</span>{/if}
    </button>
  </div>
  <p id="search-offer" class={target ? 'flex items-center gap-2 border-t border-line px-4 py-2 text-sm text-ink-2' : 'sr-only'} role="status">{#if target}<CornerDownLeft size={14} class="shrink-0 text-ink-3" aria-hidden="true" />{/if}{offer}</p>
  <div class="filters grid grid-cols-[8fr_7fr] items-center gap-2 rounded-b-card border-t border-line p-2 sm:flex sm:flex-wrap">{@render filters()}</div>
</form>

<style>
  /* The field has the focus: the whole box shows it, as a single field does. */
  .box:has(input[type='text']:focus-visible) {
    border-color: var(--focus);
    outline: 2px solid transparent;
    box-shadow:
      0 0 0 3px color-mix(in oklab, var(--focus) 24%, transparent),
      var(--shadow-card);
  }
  input[type='text']:focus-visible {
    outline: none;
  }
  @media (forced-colors: active) {
    .box:has(input[type='text']:focus-visible) {
      outline-color: Highlight;
    }
  }
  /* The filters lie in a shallow tray below the field. */
  .filters {
    background: color-mix(in oklab, var(--sunk) 55%, var(--surface));
  }
  select:focus-visible {
    outline-offset: -3px;
    border-radius: var(--radius-ctl);
  }
</style>
