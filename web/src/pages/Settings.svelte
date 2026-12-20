<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import Info from '@lucide/svelte/icons/info';
  import LogOut from '@lucide/svelte/icons/log-out';
  import Monitor from '@lucide/svelte/icons/monitor';
  import Moon from '@lucide/svelte/icons/moon';
  import Sun from '@lucide/svelte/icons/sun';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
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
    <div class="mt-6 space-y-5" role="status" aria-label={S.common.loading} data-testid="skeletons"><div class="skeleton h-96 rounded-card"></div><div class="skeleton h-36 rounded-card"></div></div>
  {:else}
    {@const state = live.storage?.state}
    <section class="card mt-6 overflow-hidden" aria-labelledby="set-storage">
      <header class="card-rule flex flex-wrap items-center justify-between gap-x-6 gap-y-2 px-5 py-4 sm:px-6">
        <h2 id="set-storage" class="title text-xl">{T.storage}</h2>
        {#if state}
          <span class={['state', state === 'ok' ? 'ok' : 'warn']}>{#if state === 'ok'}<CircleCheck size={14} aria-hidden="true" />{:else}<TriangleAlert size={14} aria-hidden="true" />{/if}{S.storage.states[state]}</span>
        {/if}
      </header>
      <div class="px-5 pt-4 pb-6 sm:px-6">
        <p class="max-w-2xl text-ink-2">{T.storageText}</p>
        <div class="well mt-4 flex flex-wrap items-center gap-x-6 gap-y-1.5 px-4 py-3">
          <div class="flex min-w-0 flex-1 basis-56 items-center gap-3">
            <HardDrive size={18} class="shrink-0 {state === 'ok' ? 'text-ok' : state ? 'text-warn' : 'text-ink-3'}" aria-hidden="true" />
            <div class="min-w-0">
              <p class="label-caps">{T.current}</p>
              <p class={settings.paper_path ? 'callno text-ink' : 'font-semibold'}>{settings.paper_path ?? T.notSet}</p>
            </div>
          </div>
          {#if live.storage?.free_bytes != null}<p class="nums text-sm text-ink-2">{T.freeOf(bytes(live.storage.free_bytes), bytes(live.storage.total_bytes))}</p>{/if}
        </div>
        <FolderSetup
          saved={settings.paper_path}
          placeholder="{settings.allowed_roots[0] ?? '/mnt'}/papers"
          hint={T.pathHint(settings.allowed_roots)}
          stale={live.storage?.state === 'not_configured'}
          onuse={useFolder}
        />
      </div>
      <p class="flex gap-2 border-t border-line bg-sunk px-5 py-3 text-sm text-ink-2 sm:px-6"><Info size={15} class="mt-0.5 shrink-0 text-ink-3" aria-hidden="true" />{T.newJobsOnly}</p>
    </section>

    <ScholarKey {settings} />

    <section class="card mt-5 overflow-hidden" aria-labelledby="set-look">
      <header class="card-rule px-5 py-4 sm:px-6"><h2 id="set-look" class="title text-xl">{T.appearance}</h2></header>
      <fieldset class="px-5 pt-4 pb-5 sm:px-6">
        <legend class="sr-only">{T.theme}</legend>
        <div class="grid gap-2.5 sm:grid-cols-3">
          {#each choices as { key, icon: Icon } (key)}
            <label class="pick flex items-center gap-3 rounded-ctl border border-line-strong bg-surface px-3.5 py-3">
              <input class="proxy-input" type="radio" name="theme" value={key} checked={theme.choice === key} onchange={() => theme.set(key)} />
              <span class="glyph flex size-9 shrink-0 items-center justify-center rounded-ctl bg-sunk text-ink-2"><Icon size={18} aria-hidden="true" /></span>
              <span class="min-w-0 flex-1"><span class="block leading-tight font-semibold">{T.themes[key]}</span><span class="block text-sm text-ink-2">{T.themeText[key]}</span></span>
              <span class="mark" aria-hidden="true"></span>
            </label>
          {/each}
        </div>
      </fieldset>
    </section>

    <section class="card mt-5 overflow-hidden" aria-labelledby="set-session">
      <header class="card-rule px-5 py-4 sm:px-6"><h2 id="set-session" class="title text-xl">{T.session}</h2></header>
      <div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-3 px-5 py-4 sm:px-6">
        <p class="text-ink-2">{T.sessionText}</p>
        <button type="button" class="btn" onclick={signOut}><LogOut size={16} aria-hidden="true" />{S.nav.signOut}</button>
      </div>
    </section>

    <footer class="mt-10 flex items-center gap-3 border-t border-line pt-5 text-sm text-ink-3">
      <Logo size={24} />
      <p><span class="font-semibold text-ink-2">{S.app.name}</span> · {S.app.fullName} · <span class="nums">{T.version(settings.version)}</span></p>
    </footer>
  {/if}
</div>

<style>
  .state {
    display: inline-flex;
    align-items: center;
    gap: 0.375rem;
    min-height: 1.625rem;
    padding: 0 0.625rem;
    border: 1px solid;
    border-radius: 999px;
    font-size: 0.8125rem;
    font-weight: 600;
  }
  .state.ok {
    border-color: var(--ok-line);
    background: var(--ok-soft);
    color: var(--ok);
  }
  .state.warn {
    border-color: var(--warn-line);
    background: var(--warn-soft);
    color: var(--warn);
  }
  .pick {
    transition:
      background-color 120ms,
      border-color 120ms;
  }
  .pick:hover {
    border-color: var(--control);
  }
  .pick:has(:checked) {
    border-color: var(--ink);
    box-shadow: inset 0 0 0 1px var(--ink);
  }
  .pick:has(:checked) .glyph {
    background: var(--ink);
    color: var(--surface);
  }
  /* A radio mark: an open hole, punched when chosen. */
  .mark {
    width: 1rem;
    height: 1rem;
    flex-shrink: 0;
    border: 1.5px solid var(--control);
    border-radius: 50%;
    background: var(--surface);
  }
  .pick:has(:checked) .mark {
    border: 4.5px solid var(--ink);
  }
</style>
