<script lang="ts">
  import type { Paper } from '../api/types';
  import { HOLES, signatureOf } from '../signature';

  // A paper's index card goes down into a drawer of the catalogue. `value` (0 to 1) is how far: 0 above the drawer,
  // 1 filed among the others. Its holes are punched into notches as it goes. `null` is a progress of unknown size:
  // the card stands half way. With `active` false the card waits above the drawer and stands still.
  // Without a paper it is a quiet picture of the catalogue, for the sign-in page.
  let {
    paper = null,
    value = 0,
    active = true,
    class: extra = '',
  }: { paper?: Paper | null; value?: number | null; active?: boolean; class?: string } = $props();

  const SAMPLE = { key: 'catalogue:pids', primary_category: null, categories: [] };
  const signature = $derived(signatureOf(paper ?? SAMPLE));
  const hue = $derived(signature.tabs[0]?.hue ?? null);
  const callno = $derived(paper?.arxiv_id ?? null);
  const part = $derived(!active ? 0 : value == null ? 0.5 : Math.max(0, Math.min(1, value)));
  const DROP = 82;
  const holes = $derived(
    signature.notches.map((notch, i) => ({ x: 106 + i * 6.4, notch: notch && (paper ? active && value != null && (i + 1) / HOLES <= part + 1e-9 : true) })),
  );
</script>

<div class="scene {extra}" class:resting={!active} aria-hidden="true">
  <svg viewBox="0 0 280 200" preserveAspectRatio="xMidYMax meet" fill="none">
    <ellipse cx="140" cy="191" rx="118" ry="5" class="floor" />

    <!-- The cards already filed, and two guide cards with tabs. -->
    <rect x="82" y="96" width="34" height="14" rx="2.5" class="guide" />
    <rect x="186" y="98" width="34" height="14" rx="2.5" class="guide" />
    {#each [104, 107.5, 111] as y (y)}<rect x="52" {y} width="176" height="40" rx="2" class="filed" />{/each}

    <!-- The card of the paper. -->
    <g class="card" style:--y="{part * DROP}px">
      <rect x="82" y="7" width="18" height="10" rx="2" class={hue == null ? 'tab hued-none' : 'tab hued'} style:--h={hue} />
      <rect x="70" y="14" width="146" height="88" rx="3" class="face" />
      {#each holes as hole, i (i)}
        {#if hole.notch}
          <path d="M{hole.x - 2} 12.8V21a2 2 0 0 0 4 0V12.8Z" class="cut" />
          <path d="M{hole.x - 2} 14V21a2 2 0 0 0 4 0V14" class="cut-edge" />
        {:else}
          <circle cx={hole.x} cy="21" r="2" class="hole" />
        {/if}
      {/each}
      {#if callno}<text x="80" y="38" class="number">{callno}</text>{/if}
      <rect x="80" y="43" width="126" height="1.4" class="rule" />
      {#each [53, 61, 69, 77] as y, i (y)}<rect x="80" {y} width={[104, 126, 88, 116][i]} height="1" class="ruled" />{/each}
    </g>

    <!-- The front of the drawer, over the cards. -->
    <rect x="40" y="118" width="200" height="68" rx="5" class="front" />
    <rect x="40" y="118" width="200" height="5" rx="2" class="lip" />
    <rect x="117" y="133" width="46" height="20" rx="2" class="holder" />
    <rect x="121" y="137" width="38" height="12" rx="1" class="label-card" />
    <rect x="126" y="142" width="22" height="2" rx="1" class="label-line" />
    <path d="M129 159a11 9 0 0 0 22 0" class="pull" />
    <circle cx="140" cy="176" r="2.5" class="rod" />
  </svg>
</div>

<style>
  .scene {
    position: relative;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    overflow: hidden;
    min-height: 8rem;
  }
  svg {
    width: 100%;
    height: 100%;
    max-height: 15rem;
  }
  .floor {
    fill: var(--ink);
    opacity: 0.06;
  }
  .guide,
  .filed {
    fill: var(--paper);
    stroke: var(--line-strong);
  }
  .card {
    transform: translateY(var(--y));
    transition: transform 700ms cubic-bezier(0.3, 0.7, 0.3, 1);
  }
  .face {
    fill: var(--paper);
    stroke: var(--paper-ink);
    stroke-width: 1.2;
  }
  .tab {
    fill: var(--hued-solid);
  }
  .hole {
    fill: var(--hole);
    stroke: var(--hole-rim);
  }
  /* A notch is cut out of the card: the scene shows through it. */
  .cut {
    fill: var(--scene, var(--sunk));
  }
  .cut-edge {
    stroke: var(--paper-ink);
    stroke-width: 1.2;
  }
  .number {
    fill: var(--paper-ink);
    font-family: var(--font-mono);
    font-size: 8px;
  }
  .rule {
    fill: var(--stamp);
    opacity: 0.7;
  }
  .ruled {
    fill: var(--paper-line);
  }
  .front {
    fill: var(--drawer);
    stroke: var(--drawer-edge);
  }
  .lip {
    fill: var(--drawer-edge);
    opacity: 0.55;
  }
  .holder {
    fill: var(--drawer-inside);
    stroke: var(--brass);
    stroke-width: 2;
  }
  .label-card {
    fill: var(--paper);
  }
  .label-line {
    fill: var(--line-strong);
  }
  .pull {
    stroke: var(--brass);
    stroke-width: 3;
    stroke-linecap: round;
  }
  .rod {
    fill: var(--brass);
  }
  .resting :is(.face, .cut-edge) {
    stroke: var(--line-strong);
  }
  @media (forced-colors: active) {
    .scene {
      display: none;
    }
  }
</style>
