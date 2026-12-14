<script lang="ts">
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import LogOut from '@lucide/svelte/icons/log-out';
  import Monitor from '@lucide/svelte/icons/monitor';
  import Moon from '@lucide/svelte/icons/moon';
  import Sun from '@lucide/svelte/icons/sun';
  import { untrack } from 'svelte';
  import { signOut } from '../lib/actions';
  import ErrorState from '../lib/components/ErrorState.svelte';
  import FolderSetup from '../lib/components/FolderSetup.svelte';
  import Logo from '../lib/components/Logo.svelte';
  import ScholarKey from '../lib/components/ScholarKey.svelte';
  import { bytes } from '../lib/format';
  import { live } from '../lib/state/live.svelte';
  import { router } from '../lib/state/router.svelte';
  import { session } from '../lib/state/session.svelte';
  import { theme, type ThemeChoice } from '../lib/state/theme.svelte';
  import { toasts } from '../lib/state/toasts.svelte';
  import { S } from '../lib/strings';

  const T = S.settings;
  const settings = $derived(session.settings);

  // The settings can be old after a reconnect or a change in another tab.
  $effect(() => {
    untrack(() => void session.loadSettings());
  });

  // A link to one section. Once, so that later changes do not move the page.
  let shownSection = '';
  $effect(() => {
    const section = router.route.params.get('section') ?? '';
    if (!settings || section === shownSection) return;
    shownSection = section;
    if (section !== 'scholar') return;
    // After the router scrolled the new page to its top.
    setTimeout(() => {
      const heading = document.getElementById('set-scholar');
      heading?.focus({ preventScroll: true });
      heading?.closest('section')?.scrollIntoView();
    });
  });

  async function useFolder(path: string) {
    await session.saveFolder(path);
    toasts.show({ kind: 'ok', title: T.saved });
  }

  const choices: { key: ThemeChoice; icon: typeof Sun }[] = [
    { key: 'system', icon: Monitor },
    { key: 'light', icon: Sun },
    { key: 'dark', icon: Moon },
  ];
</script>

<div class="frame max-w-4xl pt-7 pb-16 md:pt-9">
  <h1 tabindex="-1" class="page-title">{T.title}</h1>

  {#if session.settingsError && !settings}
    <ErrorState error={session.settingsError} onretry={() => session.loadSettings()} />
  {:else if !settings}
    <div class="mt-6 space-y-4" role="status" aria-label={S.common.loading} data-testid="skeletons"><div class="skeleton h-64"></div><div class="skeleton h-32"></div></div>
  {:else}
    <section class="card mt-6 overflow-hidden" aria-labelledby="set-storage">
      <div class="p-5 sm:p-6">
        <div class="flex flex-wrap items-start justify-between gap-x-8 gap-y-3">
          <div class="min-w-0 flex-1 basis-64">
            <h2 id="set-storage" class="title text-xl">{T.storage}</h2>
            <p class="mt-0.5 text-ink-2">{T.storageText}</p>
          </div>
          <div class="min-w-0 text-sm">
            <p class="eyebrow">{T.current}</p>
            <p class="flex items-center gap-1.5 font-semibold">
              <HardDrive size={15} class="shrink-0 {live.storage?.state === 'ok' ? 'text-ok' : 'text-sun-ink'}" aria-hidden="true" />
              <span class={settings.paper_path ? 'font-mono text-xs font-normal [overflow-wrap:anywhere]' : ''}>{settings.paper_path ?? T.notSet}</span>
            </p>
            {#if live.storage}
              <p class="nums text-ink-2">{S.storage.states[live.storage.state]}{#if live.storage.free_bytes != null}, {T.freeOf(bytes(live.storage.free_bytes), bytes(live.storage.total_bytes))}{/if}</p>
            {/if}
          </div>
        </div>
        <FolderSetup
          saved={settings.paper_path}
          placeholder="{settings.allowed_roots[0] ?? '/mnt'}/papers"
          hint={T.pathHint(settings.allowed_roots)}
          stale={live.storage?.state === 'not_configured'}
          onuse={useFolder}
        />
      </div>
      <p class="border-t border-line px-5 py-2.5 text-sm text-ink-2 sm:px-6">{T.newJobsOnly}</p>
    </section>

    <ScholarKey {settings} />

    <section class="card mt-5 p-5 sm:p-6" aria-labelledby="set-look">
      <h2 id="set-look" class="title text-xl">{T.appearance}</h2>
      <fieldset class="mt-3">
        <legend class="sr-only">{T.theme}</legend>
        <div class="grid gap-2.5 sm:grid-cols-3">
          {#each choices as { key, icon: Icon } (key)}
            <label class="pick flex items-center gap-3 rounded-ctl border border-line-strong px-4 py-2.5">
              <input class="proxy-input" type="radio" name="theme" value={key} checked={theme.choice === key} onchange={() => theme.set(key)} />
              <Icon size={19} class="shrink-0 text-ink-2" aria-hidden="true" />
              <span><span class="block leading-tight font-semibold">{T.themes[key]}</span><span class="block text-sm text-ink-2">{T.themeText[key]}</span></span>
            </label>
          {/each}
        </div>
      </fieldset>
    </section>

    <section class="card mt-5 flex flex-wrap items-center justify-between gap-4 p-5 sm:px-6" aria-labelledby="set-session">
      <div><h2 id="set-session" class="title text-xl">{T.session}</h2><p class="text-ink-2">{T.sessionText}</p></div>
      <button type="button" class="btn" onclick={signOut}><LogOut size={17} aria-hidden="true" />{S.nav.signOut}</button>
    </section>

    <footer class="mt-8 flex items-center gap-3 text-sm text-ink-3">
      <Logo size={26} />
      <p><span class="font-semibold text-ink-2">{S.app.name}</span> · {S.app.fullName} · {T.version(settings.version)}</p>
    </footer>
  {/if}
</div>

<style>
  .pick:hover {
    background: var(--raised);
  }
  .pick:has(:checked) {
    border-color: var(--ink);
    box-shadow: inset 0 0 0 1px var(--ink);
  }
</style>
