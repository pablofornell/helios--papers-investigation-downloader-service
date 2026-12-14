<script lang="ts">
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import { bytes } from '../format';
  import { live } from '../state/live.svelte';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';

  let { compact = false, class: extra = '' }: { compact?: boolean; class?: string } = $props();
  const storage = $derived(live.storage);
  const bad = $derived(storage != null && storage.state !== 'ok');
  const free = $derived(storage?.free_bytes != null ? S.storage.free(bytes(storage.free_bytes)) : '');
  const text = $derived(!storage ? S.storage.unknown : bad ? S.storage.short[storage.state] : free || S.storage.states.ok);
</script>

<a
  href={href.settings()}
  class={['flex h-9 items-center gap-2 rounded-ctl border px-2.5 text-sm font-medium whitespace-nowrap', bad ? 'border-sun-line bg-sun-soft text-ink' : 'border-transparent text-ink-2 hover:bg-raised hover:text-ink', extra]}
  aria-label={storage ? S.storage.statusLabel(S.storage.states[storage.state], free) : `${S.storage.label}: ${S.storage.unknown}`}
  title={storage ? [S.storage.states[storage.state], storage.path, storage.message].filter(Boolean).join(' · ') : undefined}
  data-testid="storage-status"
>
  {#if bad}<TriangleAlert size={17} class="shrink-0 text-sun-ink" aria-hidden="true" />{:else}<HardDrive size={17} class="shrink-0 text-ink-3" aria-hidden="true" />{/if}
  <span class={['nums truncate', compact && 'max-xs:sr-only md:max-lg:sr-only']}>{text}</span>
</a>
