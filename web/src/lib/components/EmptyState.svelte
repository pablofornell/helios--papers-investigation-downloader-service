<script lang="ts">
  import type { Snippet } from 'svelte';

  // A blank index card. Calm: nothing written on it yet. Error: a stamp across it.
  let {
    title,
    text,
    detail = null,
    tone = 'calm',
    level = 2,
    children,
  }: {
    title: string;
    text: string;
    detail?: string | null;
    tone?: 'calm' | 'error';
    level?: 2 | 3;
    children?: Snippet;
  } = $props();

  const holes = Array.from({ length: 9 }, (_, i) => i);
</script>

<div class="flex flex-col items-center px-4 py-12 text-center sm:py-16">
  <svg width="132" height="88" viewBox="0 0 132 88" fill="none" aria-hidden="true">
    <rect x="14" y="10" width="112" height="72" rx="4" class="behind" />
    <rect x="6" y="4" width="112" height="72" rx="4" class="face" />
    {#each holes as i (i)}
      <circle cx={17 + i * 11} cy="12" r="2.4" class="hole" />
    {/each}
    <rect x="14" y="24" width="96" height="1.5" rx="0.75" class="rule" />
    {#each [34, 43, 52, 61] as y (y)}<rect x="14" {y} width="96" height="1" class="ruled" />{/each}
    {#if tone === 'error'}
      <g class="stamp" transform="rotate(-8 62 46)">
        <circle cx="62" cy="46" r="17" stroke-width="2.5" />
        <path d="m55 39 14 14m0-14L55 53" stroke-width="3" stroke-linecap="round" />
      </g>
    {/if}
  </svg>
  <svelte:element this={`h${level}`} class="title mt-5 text-xl text-balance">{title}</svelte:element>
  <p class="mt-1.5 max-w-md text-pretty text-ink-2">{text}</p>
  {#if detail}<p class="callno mt-2.5 max-w-md text-xs text-ink-3">{detail}</p>{/if}
  {#if children}<div class="mt-6 flex flex-wrap justify-center gap-2">{@render children()}</div>{/if}
</div>

<style>
  .behind {
    fill: var(--sunk);
    stroke: var(--line);
  }
  .face {
    fill: var(--surface);
    stroke: var(--line-strong);
  }
  .hole {
    fill: var(--hole);
    stroke: var(--hole-rim);
  }
  .rule {
    fill: var(--stamp);
    opacity: 0.6;
  }
  .ruled {
    fill: var(--line);
  }
  .stamp {
    stroke: var(--danger);
    fill: color-mix(in oklab, var(--danger) 8%, transparent);
  }
  .stamp path {
    fill: none;
  }
</style>
