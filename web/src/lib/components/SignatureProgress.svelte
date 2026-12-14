<script lang="ts">
  import type { Paper } from '../api/types';
  import Signature from './Signature.svelte';

  // The signature develops with the download. The number is always written near it too.
  let {
    paper,
    value,
    direction = 'right',
    label,
    class: extra = '',
  }: {
    paper: Paper;
    /** 0 to 1, or null when the size is not known. */
    value: number | null;
    direction?: 'right' | 'bottom';
    label?: string;
    class?: string;
  } = $props();

  const part = $derived(value == null ? 1 : Math.max(0, Math.min(1, value)));
  const clip = $derived(direction === 'right' ? `inset(0 ${(1 - part) * 100}% 0 0)` : `inset(0 0 ${(1 - part) * 100}% 0)`);
</script>

<span
  class="relative block {extra}"
  role={label ? 'progressbar' : undefined}
  aria-hidden={label ? undefined : 'true'}
  aria-label={label}
  aria-valuemin={label ? 0 : undefined}
  aria-valuemax={label ? 100 : undefined}
  aria-valuenow={label && value != null ? Math.floor(part * 100) : undefined}
>
  <Signature {paper} {direction} class="off absolute inset-0" />
  <span class={['lit absolute inset-0 block', value == null && 'breathe']} style:clip-path={clip}><Signature {paper} {direction} class="absolute inset-0" /></span>
</span>

<style>
  :global(.off) {
    opacity: 0.22;
    filter: grayscale(0.85);
  }
  .lit {
    transition: clip-path 500ms linear;
  }
  .breathe {
    animation: breathe 2.4s ease-in-out infinite alternate;
  }
  @keyframes breathe {
    from {
      opacity: 0.35;
    }
  }
</style>
