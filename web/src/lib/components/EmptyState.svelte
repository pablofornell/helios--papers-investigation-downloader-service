<script lang="ts">
  import type { Snippet } from 'svelte';

  // A photographic plate. Calm: not exposed yet, only the marks of its scale. Error: the light is blocked.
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

  const ticks = Array.from({ length: 25 }, (_, i) => i);
</script>

<div class="flex flex-col items-center px-4 py-12 text-center sm:py-16">
  <svg width="208" height="62" viewBox="0 0 208 62" fill="none" aria-hidden="true">
    <rect x="4.75" y="8.75" width="198.5" height="30.5" rx="2" fill="var(--surface)" stroke="var(--line-strong)" stroke-width="1.5" />
    {#each ticks as i (i)}
      <line x1={8 + i * 8} x2={8 + i * 8} y1="46" y2={i % 6 === 0 ? 56 : 51} stroke={i % 6 === 0 ? 'var(--ink-3)' : 'var(--line-strong)'} stroke-width="1.5" />
    {/each}
    {#if tone === 'calm'}
      {#each [18, 150, 250] as hue, i (hue)}
        <line x1={44 + i * 58} x2={44 + i * 58} y1="14" y2="34" stroke="oklch(var(--hue-solid) {hue})" stroke-width="2.5" stroke-linecap="round" opacity="0.8" />
      {/each}
    {:else}
      <path d="m94 14 20 20M114 14 94 34" stroke="var(--danger)" stroke-width="2.5" stroke-linecap="round" />
    {/if}
  </svg>
  <svelte:element this={`h${level}`} class="title mt-5 text-xl text-balance">{title}</svelte:element>
  <p class="mt-1.5 max-w-md text-pretty text-ink-2">{text}</p>
  {#if detail}<p class="mt-2 max-w-md font-mono text-xs text-ink-3 [overflow-wrap:anywhere]">{detail}</p>{/if}
  {#if children}<div class="mt-5 flex flex-wrap justify-center gap-2">{@render children()}</div>{/if}
</div>
