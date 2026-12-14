<script lang="ts">
  import { categoryName, fieldOf } from '../arxiv';

  // A category: its code and, with `named`, its name. The small bar has the hue of the field.
  let { category, named = false, class: extra = '' }: { category: string; named?: boolean; class?: string } = $props();
  const field = $derived(fieldOf(category));
</script>

<span class={['tag inline-flex min-w-0 items-center gap-1.5', field ? 'hued' : 'hued-none', extra]} style:--h={field?.hue} title={categoryName(category)}>
  <span class="bar" aria-hidden="true"></span>
  <span class="truncate">{#if named}<span class="text-ink">{categoryName(category)}</span>{' '}{/if}<span class={named ? 'text-ink-3' : ''}>{category}</span></span>
</span>

<style>
  .bar {
    width: 0.1875rem;
    height: 0.75em;
    flex-shrink: 0;
    border-radius: 1px;
    background: var(--hued-solid);
    forced-color-adjust: none;
  }
</style>
