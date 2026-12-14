<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import { tick, type Snippet } from 'svelte';

  // A quiet button, "Label  Value", with a small panel below it. Escape and a click outside close the panel.
  let {
    label,
    value,
    active = false,
    children,
  }: { label: string; value: string; active?: boolean; children: Snippet<[() => void]> } = $props();

  const id = $props.id();
  let open = $state(false);
  let button = $state<HTMLButtonElement>();
  let panel = $state<HTMLElement>();

  function close() {
    open = false;
    button?.focus();
  }
  async function toggle() {
    open = !open;
    if (!open) return;
    await tick();
    // Keep it on a narrow screen.
    const over = panel ? panel.getBoundingClientRect().right + 12 - document.documentElement.clientWidth : 0;
    if (panel && over > 0) panel.style.left = `${-over}px`;
    panel?.querySelector<HTMLElement>('button, input')?.focus();
  }
</script>

<div
  class="relative"
  role="presentation"
  onfocusout={(event) => {
    const next = event.relatedTarget as Node | null;
    if (open && next && !(event.currentTarget as HTMLElement).contains(next)) open = false;
  }}
  onkeydown={(event) => {
    if (event.key !== 'Escape' || !open) return;
    event.stopPropagation();
    close();
  }}
>
  <button bind:this={button} type="button" class="pill max-sm:w-full" data-active={active || undefined} aria-haspopup="dialog" aria-expanded={open} aria-controls={open ? `${id}-panel` : undefined} onclick={toggle}>
    <span class="font-normal text-ink-3">{label}</span><span class="nums min-w-0 flex-1 truncate text-left">{value}</span>
    <ChevronDown size={15} class="shrink-0 text-ink-3 transition-transform {open ? 'rotate-180' : ''}" aria-hidden="true" />
  </button>
  {#if open}
    <div bind:this={panel} id="{id}-panel" role="dialog" aria-label={label} class="card absolute top-full left-0 z-20 mt-1.5 w-64 p-3 shadow-pop">{@render children(close)}</div>
  {/if}
</div>

<svelte:window
  onpointerdown={(event) => {
    if (open && !panel?.contains(event.target as Node) && !button?.contains(event.target as Node)) open = false;
  }}
/>
