<script lang="ts">
  import { onDestroy, type Snippet } from 'svelte';
  import { toasts } from '../state/toasts.svelte';
  import { S } from '../strings';

  // What can be done with the selected papers. It stands at the bottom of the window, above the tabs of a phone.
  let { count, children, onclear }: { count: number; children: Snippet; onclear: () => void } = $props();
  let height = $state(0);
  $effect(() => {
    toasts.lift = height + 12;
  });
  onDestroy(() => (toasts.lift = 0));
</script>

<div bind:clientHeight={height} class="bar sticky z-20 mt-4 flex flex-wrap items-center gap-x-4 gap-y-2 rounded-card border border-line-strong bg-surface px-4 py-2.5 shadow-pop" role="region" aria-label={S.batch.label} data-testid="batch">
  <p class="nums mr-auto font-semibold" role="status">{S.batch.count(count)}</p>
  <button type="button" class="btn btn-ghost" onclick={onclear}>{S.batch.clear}</button>
  {@render children()}
</div>

<style>
  .bar {
    bottom: calc(4.25rem + env(safe-area-inset-bottom));
    animation: rise 150ms ease-out;
  }
  @media (width >= 48rem) {
    .bar {
      bottom: 1rem;
    }
  }
</style>
