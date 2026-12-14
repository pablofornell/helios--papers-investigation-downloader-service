<script lang="ts">
  import Compass from '@lucide/svelte/icons/compass';
  import Download from '@lucide/svelte/icons/download';
  import FileInput from '@lucide/svelte/icons/file-input';
  import Library from '@lucide/svelte/icons/library';
  import LogOut from '@lucide/svelte/icons/log-out';
  import Moon from '@lucide/svelte/icons/moon';
  import Search from '@lucide/svelte/icons/search';
  import SettingsIcon from '@lucide/svelte/icons/settings-2';
  import Sun from '@lucide/svelte/icons/sun';
  import type { Snippet } from 'svelte';
  import { signOut } from '../actions';
  import { live } from '../state/live.svelte';
  import { href, router } from '../state/router.svelte';
  import { theme } from '../state/theme.svelte';
  import { S } from '../strings';
  import Logo from './Logo.svelte';
  import NowRunning from './NowRunning.svelte';
  import StorageStatus from './StorageStatus.svelte';

  // Wide: a rail with words. Middle: a narrow rail with small words. Phone: a bar above and tabs below.
  let { onpalette, children }: { onpalette: () => void; children: Snippet } = $props();

  const mac = /mac|iphone|ipad/i.test(navigator.platform);
  const items = [
    { name: 'discover', label: S.nav.discover, href: href.discover(), icon: Compass },
    { name: 'import', label: S.nav.import, href: href.import(), icon: FileInput },
    { name: 'downloads', label: S.nav.downloads, href: href.downloads(), icon: Download },
    { name: 'library', label: S.nav.library, href: href.library(), icon: Library },
    { name: 'settings', label: S.nav.settings, href: href.settings(), icon: SettingsIcon },
  ];
  const current = $derived({ paper: 'discover', job: 'library', read: 'library' }[router.route.name as string] ?? router.route.name);
  const themeLabel = $derived(theme.dark ? S.nav.toLight : S.nav.toDark);
</script>

{#snippet badge()}
  {#if live.active > 0}
    <span class="nums inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full bg-act px-1 text-[0.6875rem] font-semibold text-on-act" aria-hidden="true">{live.active}</span>
    <span class="sr-only">, {S.nav.activeCount(live.active)}</span>
  {/if}
{/snippet}

{#snippet themeButton()}
  <button type="button" class="btn btn-ghost btn-icon" onclick={() => theme.toggle()} aria-label={themeLabel} title={themeLabel}>
    {#if theme.dark}<Sun size={18} aria-hidden="true" />{:else}<Moon size={18} aria-hidden="true" />{/if}
  </button>
{/snippet}

<div class="md:grid md:grid-cols-[5rem_minmax(0,1fr)] lg:grid-cols-[14rem_minmax(0,1fr)]">
  <header class="sticky top-0 z-30 flex h-14 items-center gap-1 border-b border-line bg-bg px-3 md:hidden">
    <a href={href.discover()} class="mr-auto flex items-center gap-2 rounded-ctl pr-1" aria-label={S.nav.home}>
      <Logo size={28} /><span class="title text-xl leading-none">{S.app.name}</span>
    </a>
    <StorageStatus compact />
    <button type="button" class="btn btn-ghost btn-icon" onclick={onpalette} aria-label={S.nav.openPalette}><Search size={18} aria-hidden="true" /></button>
    {@render themeButton()}
  </header>

  <div class="rail sticky top-0 hidden h-dvh flex-col border-r border-line md:flex">
    <a href={href.discover()} class="flex items-center gap-2.5 rounded-ctl px-5 pt-5 pb-4 max-lg:justify-center max-lg:px-0" aria-label={S.nav.home}>
      <Logo size={30} /><span class="title text-2xl leading-none max-lg:hidden">{S.app.name}</span>
    </a>
    <button
      type="button"
      onclick={onpalette}
      class="mx-3 mb-3 flex h-9 items-center gap-2 rounded-ctl border border-line bg-surface px-2.5 text-sm text-ink-3 hover:border-line-strong hover:text-ink-2 max-lg:justify-center"
      aria-keyshortcuts={mac ? 'Meta+K' : 'Control+K'}
      aria-label={S.nav.openPalette}
    >
      <Search size={16} aria-hidden="true" /><span class="max-lg:hidden">{S.nav.jump}</span>
      <kbd class="kbd ml-auto max-lg:hidden" aria-hidden="true">{mac ? S.palette.keys.command : S.palette.keys.ctrl} {S.palette.keys.k}</kbd>
    </button>
    <nav aria-label={S.nav.label} class="px-3">
      <ul class="space-y-0.5">
        {#each items as item (item.name)}
          {@const Icon = item.icon}
          <li>
            <a
              href={item.href}
              aria-current={current === item.name ? 'page' : undefined}
              class="nav flex items-center rounded-ctl font-medium text-ink-2 hover:bg-raised hover:text-ink aria-[current=page]:text-ink max-lg:flex-col max-lg:gap-0.5 max-lg:py-2 max-lg:text-[0.6875rem] max-lg:leading-4 lg:h-9.5 lg:gap-3 lg:px-2.5"
            >
              <span class="relative"><Icon size={18} aria-hidden="true" />{#if item.name === 'downloads' && live.active}<span class="absolute -top-2 left-3 lg:hidden">{@render badge()}</span>{/if}</span>
              {item.label}
              {#if item.name === 'downloads'}<span class="ml-auto max-lg:hidden">{@render badge()}</span>{/if}
            </a>
          </li>
        {/each}
      </ul>
    </nav>
    <div class="mt-auto px-3 pb-3 max-lg:flex max-lg:flex-col max-lg:items-center">
      <div class="mb-2 max-lg:hidden"><NowRunning /></div>
      <StorageStatus compact class="max-lg:justify-center" />
      <div class="mt-1 flex max-lg:flex-col lg:border-t lg:border-line lg:pt-2">
        {@render themeButton()}
        <button type="button" class="btn btn-ghost btn-icon" onclick={signOut} aria-label={S.nav.signOut} title={S.nav.signOut}><LogOut size={18} aria-hidden="true" /></button>
      </div>
    </div>
  </div>

  <div class="min-w-0">{@render children()}</div>
</div>

<nav aria-label={S.nav.label} class="pb-safe fixed inset-x-0 bottom-0 z-30 border-t border-line bg-bg md:hidden">
  <ul class="grid grid-cols-5">
    {#each items as item (item.name)}
      {@const Icon = item.icon}
      <li>
        <a href={item.href} aria-current={current === item.name ? 'page' : undefined} class="tab flex h-14 flex-col items-center justify-center gap-0.5 text-[0.6875rem] leading-4 font-medium text-ink-3 aria-[current=page]:text-ink">
          <span class="relative"><Icon size={20} aria-hidden="true" />{#if item.name === 'downloads' && live.active}<span class="absolute -top-2 left-3">{@render badge()}</span>{/if}</span>
          {item.label}
        </a>
      </li>
    {/each}
  </ul>
</nav>

<style>
  .nav,
  .tab {
    position: relative;
  }
  .nav[aria-current='page'] {
    background: var(--raised);
    font-weight: 600;
  }
  .tab[aria-current='page']::after {
    content: '';
    position: absolute;
    inset: 0 32% auto;
    height: 2px;
    background: var(--ink);
  }
  /* The whole spectrum once, as a hairline: the edge between the rail and the page. */
  .rail::after {
    content: '';
    position: absolute;
    inset: 0 -1px 0 auto;
    width: 2px;
    background: linear-gradient(
      oklch(var(--hue-solid) 18), oklch(var(--hue-solid) 60), oklch(var(--hue-solid) 95), oklch(var(--hue-solid) 146), oklch(var(--hue-solid) 192),
      oklch(var(--hue-solid) 244), oklch(var(--hue-solid) 306)
    );
    opacity: 0.75;
    forced-color-adjust: none;
  }
</style>
