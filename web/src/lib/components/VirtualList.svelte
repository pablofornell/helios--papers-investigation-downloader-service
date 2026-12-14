<script lang="ts" generics="T extends { id: string }">
  import { onMount, type Snippet } from 'svelte';

  // Only the rows near the window are in the page. All rows have one height, so the place of each is known.
  let { items, height, row, label }: { items: T[]; height: number; row: Snippet<[T]>; label: string } = $props();

  const OVER = 8;
  let box: HTMLElement;
  let first = $state(0);
  let last = $state(24);

  function measure() {
    const top = box.getBoundingClientRect().top;
    const start = Math.max(0, Math.floor(-top / height) - OVER);
    first = Math.min(start, Math.max(0, items.length - 1));
    last = Math.ceil((window.innerHeight - top) / height) + OVER;
  }
  onMount(measure);
  $effect(() => {
    void items.length;
    void height;
    measure();
  });
  const shown = $derived(items.slice(first, Math.max(last, first + 1)));
</script>

<svelte:window onscroll={measure} onresize={measure} />

<div bind:this={box} style:height="{items.length * height}px">
  <ul aria-label={label} style:transform="translateY({first * height}px)" data-testid="rows">
    {#each shown as item, i (item.id)}
      <li style:height="{height}px" aria-setsize={items.length} aria-posinset={first + i + 1}>{@render row(item)}</li>
    {/each}
  </ul>
</div>
