<script lang="ts">
  import type { Paper } from '../api/types';
  import Signature from './Signature.svelte';

  // A download, or any progress of one paper: its card edge is punched from the start to the end, and a rule fills.
  // The number is always written near it too. With `label` it is a `progressbar` for screen readers.
  let {
    paper,
    value,
    direction = 'right',
    label,
    class: extra = '',
  }: {
    paper: Pick<Paper, 'key' | 'primary_category' | 'categories'>;
    /** 0 to 1, or null when the size is not known. */
    value: number | null;
    direction?: 'right' | 'bottom';
    label?: string;
    class?: string;
  } = $props();

  const part = $derived(value == null ? null : Math.max(0, Math.min(1, value)));
</script>

<span
  class="block {extra}"
  role={label ? 'progressbar' : undefined}
  aria-hidden={label ? undefined : 'true'}
  aria-label={label}
  aria-valuemin={label ? 0 : undefined}
  aria-valuemax={label ? 100 : undefined}
  aria-valuenow={label && part != null ? Math.floor(part * 100) : undefined}
>
  <Signature {paper} {direction} value={part} spread class="size-full" />
</span>
