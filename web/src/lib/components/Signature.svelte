<script lang="ts">
  import type { Paper } from '../api/types';
  import { HOLES, signatureOf } from '../signature';

  // The edge of a paper's index card: a tab in the hue of its field, then a row of holes, some of them punched open
  // into notches. It repeats what the title and the categories say, so it is hidden from screen readers.
  //
  // It fills the box it gets: the thickness of the box sets the size of the holes (at most 10 px), and the edge is
  // at the left (`bottom`, a column, the default) or at the top (`right`, a row). `spread` spaces the holes over the whole length.
  // With `value` it is a progress: the notches are punched from the start of the edge up to `value` (0 to 1), and a
  // rule along the far side fills. `null` is a progress of unknown size. A box thinner than 9 px shows only the rule.
  let {
    paper,
    direction = 'bottom',
    value,
    spread = false,
    tab = true,
    class: extra = '',
  }: {
    paper: Pick<Paper, 'key' | 'primary_category' | 'categories'>;
    direction?: 'right' | 'bottom';
    value?: number | null;
    spread?: boolean;
    tab?: boolean;
    class?: string;
  } = $props();

  const signature = $derived(signatureOf(paper));
  const main = $derived(signature.tabs[0]!);
  const progress = $derived(value !== undefined);
  const part = $derived(value == null ? 1 : Math.max(0, Math.min(1, value)));
  const reached = (i: number) => !progress || (i + 1) / HOLES <= part + 1e-9;
</script>

<span class={['sig', extra]} data-dir={direction} aria-hidden="true" data-testid="signature">
  <span class={['edge', spread && 'spread', value === null && 'breathe']}>
    {#if tab}<span class={['tab', main.hue == null ? 'hued-none' : 'hued']} style:--h={main.hue}></span>{/if}
    {#each signature.notches as notch, i (i)}
      <span class={['hole', notch && reached(i) && 'notch', !reached(i) && 'ahead']}></span>
    {/each}
  </span>
  {#if progress}<span class="rule"><span class="fill" style:--part={part}></span></span>{/if}
</span>

<style>
  .sig {
    /* The holes and the rule are drawn with backgrounds, which forced colors remove. */
    forced-color-adjust: none;
    position: relative;
    display: block;
    flex-shrink: 0;
    overflow: hidden;
    container-type: size;
    min-width: 2px;
    min-height: 2px;
  }
  .edge {
    position: absolute;
    inset: 0;
    display: flex;
    /* --d: the diameter of a hole. --c: from the edge to the middle of a hole. */
    --d: clamp(2px, min(44cqh, 100cqw / 36), 10px);
    --c: min(50cqh, var(--d) * 1.2);
    gap: var(--d);
    align-items: flex-start;
  }
  .spread {
    justify-content: space-between;
    gap: 0;
  }
  .hole,
  .tab {
    flex: none;
    width: var(--d);
    height: var(--d);
    margin-top: calc(var(--c) - var(--d) / 2);
    transition:
      background-color 300ms,
      box-shadow 300ms,
      opacity 300ms;
  }
  .hole {
    border-radius: 50%;
    background: var(--hole);
    box-shadow: inset 0 0 0 max(1px, calc(var(--d) * 0.16)) var(--hole-rim);
  }
  /* Punched open: the hole runs out to the edge of the card. */
  .notch {
    height: calc(var(--c) + var(--d) / 2);
    margin-top: 0;
    border-radius: 0 0 999px 999px;
    background: var(--notch);
    box-shadow: none;
  }
  .ahead {
    opacity: 0.45;
  }
  .tab {
    width: calc(var(--d) * 1.6);
    height: calc(var(--c) + var(--d) / 2);
    margin-top: 0;
    border-radius: 0 0 2px 2px;
    background: var(--hued-solid);
  }
  .rule {
    position: absolute;
    inset: auto 0 0;
    height: clamp(1px, 18cqh, 3px);
    border-radius: 2px;
    background: var(--line);
    overflow: hidden;
  }
  .fill {
    display: block;
    width: calc(var(--part) * 100%);
    height: 100%;
    background: var(--stamp);
    transition: width 500ms linear;
  }
  .breathe {
    animation: breathe 2.4s ease-in-out infinite alternate;
  }
  @keyframes breathe {
    from {
      opacity: 0.4;
    }
  }

  /* A column: the edge is at the left. */
  [data-dir='bottom'] .edge {
    flex-direction: column;
    align-items: flex-start;
    --d: clamp(2px, min(44cqw, 100cqh / 36), 10px);
    --c: min(50cqw, var(--d) * 1.2);
  }
  [data-dir='bottom'] :is(.hole, .tab) {
    margin-top: 0;
    margin-left: calc(var(--c) - var(--d) / 2);
  }
  [data-dir='bottom'] .notch {
    width: calc(var(--c) + var(--d) / 2);
    height: var(--d);
    margin-left: 0;
    border-radius: 0 999px 999px 0;
  }
  [data-dir='bottom'] .tab {
    width: calc(var(--c) + var(--d) / 2);
    height: calc(var(--d) * 1.6);
    margin-left: 0;
    border-radius: 0 2px 2px 0;
  }
  [data-dir='bottom'] .rule {
    inset: 0 0 0 auto;
    width: clamp(1px, 18cqw, 3px);
    height: auto;
  }
  [data-dir='bottom'] .fill {
    width: 100%;
    height: calc(var(--part) * 100%);
    transition-property: height;
  }

  /* Too thin for holes: only the rule. */
  @container (height < 9px) {
    [data-dir='right'] .edge {
      display: none;
    }
    [data-dir='right'] .rule {
      height: 100%;
    }
  }
  @container (width < 9px) {
    [data-dir='bottom'] .edge {
      display: none;
    }
    [data-dir='bottom'] .rule {
      width: 100%;
    }
  }
</style>
