<script lang="ts">
  import type { Paper } from '../api/types';
  import { signatureBackground } from '../signature';

  // The spectral signature of a paper. It repeats what the title and the categories say, so it is hidden from
  // screen readers.
  let {
    paper,
    direction = 'bottom',
    class: extra = '',
  }: { paper: Pick<Paper, 'key' | 'primary_category' | 'categories'>; direction?: 'right' | 'bottom'; class?: string } = $props();
</script>

<span class="sig {extra}" style:background={signatureBackground(paper, direction)} aria-hidden="true" data-testid="signature"></span>

<style>
  .sig {
    display: block;
    flex-shrink: 0;
    border-radius: 2px;
    forced-color-adjust: none;
  }
  :global([data-theme='dark']) .sig {
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.06);
  }
</style>
