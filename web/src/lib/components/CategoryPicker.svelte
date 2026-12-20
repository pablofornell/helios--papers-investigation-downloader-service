<script lang="ts">
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Search from '@lucide/svelte/icons/search';
  import X from '@lucide/svelte/icons/x';
  import { untrack } from 'svelte';
  import { categoryName, fieldById, FIELDS, fieldOf, type Field } from '../arxiv';
  import { S } from '../strings';
  import Dialog from './Dialog.svelte';
  import FieldTag from './FieldTag.svelte';

  // All fields and categories of arXiv. A whole field and its categories exclude each other.
  let { chosen, onclose, onapply }: { chosen: string[]; onclose: () => void; onapply: (categories: string[]) => void } = $props();

  const id = $props.id();
  let picked = $state<string[]>(untrack(() => [...chosen]));
  let text = $state('');
  let open = $state.raw<Field>(untrack(() => fieldOf(chosen[0]) ?? fieldById('cs')!));
  /** On a phone, the fields and the categories take turns. */
  let inside = $state(untrack(() => Boolean(chosen.length && fieldOf(chosen[0])?.categories.length)));

  const countIn = (field: Field) => picked.filter((one) => fieldOf(one) === field).length;
  const words = $derived(text.trim().toLowerCase().split(/\s+/).filter(Boolean));
  const hits = $derived(
    words.length
      ? FIELDS.map((field) => ({
          field,
          whole: words.every((word) => `${field.id} ${field.name}`.toLowerCase().includes(word)),
          categories: field.categories.filter((category) => words.every((word) => `${category.id} ${category.name} ${field.name}`.toLowerCase().includes(word))),
        })).filter((hit) => hit.whole || hit.categories.length)
      : [],
  );

  function toggle(category: string) {
    if (picked.includes(category)) {
      picked = picked.filter((one) => one !== category);
      return;
    }
    const whole = !category.includes('.');
    const field = category.split('.')[0]!;
    picked = [...picked.filter((one) => (whole ? one.split('.')[0] !== field : one !== field)), category];
  }
  const changed = $derived([...picked].sort().join() !== [...chosen].sort().join());
</script>

{#snippet row(category: string, label: string)}
  <label class="flex min-h-10 items-center gap-3 rounded-ctl px-3 py-1.5 hover:bg-raised">
    <input type="checkbox" class="size-4 shrink-0" checked={picked.includes(category)} onchange={() => toggle(category)} />
    <span class="min-w-0 flex-1 leading-snug">{label}</span>
    <span class="shrink-0 text-sm text-ink-3">{category}</span>
  </label>
{/snippet}

<Dialog labelledby="{id}-title" class="picker" {onclose}>
  <div class="flex h-full flex-col">
    <div class="flex items-center justify-between gap-3 px-5 pt-4 pb-3">
      <h2 id="{id}-title" class="title text-xl">{S.picker.title}</h2>
      <button type="button" class="btn btn-ghost btn-icon btn-sm" aria-label={S.common.close} onclick={onclose}><X size={17} aria-hidden="true" /></button>
    </div>
    <div class="relative mx-5 mb-3">
      <Search size={17} class="pointer-events-none absolute top-3 left-3 text-ink-3" aria-hidden="true" />
      <!-- svelte-ignore a11y_autofocus -->
      <input type="search" class="input pl-9" bind:value={text} autofocus placeholder={S.picker.filter} aria-label={S.picker.filter} autocomplete="off" spellcheck="false" />
    </div>

    <div class="min-h-0 flex-1 border-y border-line">
      {#if words.length}
        <div class="h-full overflow-y-auto p-2" data-testid="picker-hits">
          {#each hits as hit (hit.field.id)}
            <p class="hued flex items-center gap-2 px-3 pt-2.5 pb-1 text-sm font-semibold" style:--h={hit.field.hue}><span class="dot" aria-hidden="true"></span>{hit.field.name}</p>
            {#if hit.whole}{@render row(hit.field.id, hit.field.categories.length ? S.picker.all(hit.field.name) : hit.field.name)}{/if}
            {#each hit.categories as category (category.id)}{@render row(category.id, category.name)}{/each}
          {:else}
            <p class="px-3 py-8 text-center text-ink-2">{S.picker.none}</p>
          {/each}
        </div>
      {:else}
        <div class="grid h-full sm:grid-cols-[16.5rem_minmax(0,1fr)]">
          <ul class={['overflow-y-auto border-line p-2 sm:border-r sm:bg-sunk', inside && 'max-sm:hidden']} aria-label={S.picker.fields}>
            {#each FIELDS as field (field.id)}
              {@const n = countIn(field)}
              <li class="hued" style:--h={field.hue}>
                {#if field.categories.length}
                  <button type="button" class={['flex min-h-9 w-full items-center gap-2.5 rounded-ctl border border-transparent px-3 py-1 text-left hover:bg-raised', field === open && 'sm:border-line sm:bg-surface sm:font-semibold sm:shadow-ctl sm:hover:bg-surface']} aria-current={field === open ? 'true' : undefined} onclick={() => { open = field; inside = true; }}>
                    <span class="dot" aria-hidden="true"></span><span class="min-w-0 flex-1 leading-snug">{field.name}</span>
                    {#if n}<span class="badge badge-ink">{n}<span class="sr-only"> {S.picker.chosenWord}</span></span>{/if}
                    <ChevronRight size={15} class="shrink-0 text-ink-3" aria-hidden="true" />
                  </button>
                {:else}
                  <label class="flex min-h-9 items-center gap-2.5 rounded-ctl border border-transparent px-3 py-1 hover:bg-raised">
                    <span class="dot" aria-hidden="true"></span><span class="min-w-0 flex-1 leading-snug">{field.name}</span>
                    <input type="checkbox" class="size-4" checked={picked.includes(field.id)} onchange={() => toggle(field.id)} />
                  </label>
                {/if}
              </li>
            {/each}
          </ul>
          <div class={['overflow-y-auto p-2', !inside && 'max-sm:hidden']}>
            <button type="button" class="btn btn-ghost btn-sm mb-1 sm:hidden" onclick={() => (inside = false)}><ChevronLeft size={16} aria-hidden="true" />{S.picker.back}</button>
            <div role="group" aria-label={S.picker.categoriesOf(open.name)}>
              <div class="mb-1 border-b border-line pb-1 font-semibold">{@render row(open.id, S.picker.all(open.name))}</div>
              {#each open.categories as category (category.id)}{@render row(category.id, category.name)}{/each}
            </div>
          </div>
        </div>
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-x-3 gap-y-2 px-5 py-3">
      <ul class="flex max-h-16 min-w-0 flex-1 basis-60 flex-wrap gap-1.5 overflow-y-auto" aria-label={S.picker.chosen}>
        {#each picked as category (category)}
          <li><button type="button" class="chip" aria-label={S.picker.remove(categoryName(category))} onclick={() => toggle(category)}><FieldTag {category} /><X size={13} aria-hidden="true" /></button></li>
        {:else}
          <li class="text-sm text-ink-3">{S.picker.nothing}</li>
        {/each}
      </ul>
      <div class="ml-auto flex gap-2">
        {#if picked.length}<button type="button" class="btn" onclick={() => (picked = [])}>{S.picker.clear}</button>{/if}
        <button type="button" class="btn btn-primary" onclick={() => (changed ? onapply([...picked]) : onclose())}>{S.picker.apply}</button>
      </div>
    </div>
  </div>
</Dialog>

<style>
  :global(dialog.modal.picker) {
    width: min(50rem, calc(100vw - 1.5rem));
    height: min(40rem, calc(100dvh - 2rem));
    overflow: hidden;
  }
  .dot {
    width: 0.1875rem;
    height: 1rem;
    flex-shrink: 0;
    border-radius: 1px;
    background: var(--hued-solid);
    forced-color-adjust: none;
  }
</style>
