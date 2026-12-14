<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Banners from './lib/components/Banners.svelte';
  import ConfirmDialog from './lib/components/ConfirmDialog.svelte';
  import EmptyState from './lib/components/EmptyState.svelte';
  import Logo from './lib/components/Logo.svelte';
  import Palette from './lib/components/Palette.svelte';
  import Shell from './lib/components/Shell.svelte';
  import Spinner from './lib/components/Spinner.svelte';
  import Toasts from './lib/components/Toasts.svelte';
  import { percent } from './lib/format';
  import { confirm } from './lib/state/confirm.svelte';
  import { live } from './lib/state/live.svelte';
  import { router } from './lib/state/router.svelte';
  import { arxiv } from './lib/state/search.svelte';
  import { session } from './lib/state/session.svelte';
  import { toasts } from './lib/state/toasts.svelte';
  import { S } from './lib/strings';
  import { tex } from './lib/tex';
  import Discover from './pages/Discover.svelte';
  import Downloads from './pages/Downloads.svelte';
  import Import from './pages/Import.svelte';
  import Library from './pages/Library.svelte';
  import Login from './pages/Login.svelte';
  import NotFound from './pages/NotFound.svelte';
  import PaperPage from './pages/PaperPage.svelte';
  import Settings from './pages/Settings.svelte';

  let palette = $state(false);
  const route = $derived(router.route);

  onMount(() => {
    void session.start();
  });

  // Keep knocking while the server is away.
  $effect(() => {
    if (session.phase !== 'unreachable') return;
    const timer = setInterval(() => void session.start(), 4000);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (session.phase === 'signed_in') return;
    untrack(() => {
      palette = false;
      confirm.answer(false);
    });
  });

  const paperOf = (title: string) => (title.length > 70 ? `${title.slice(0, 69)}…` : title);
  const pageName = $derived.by(() => {
    if (session.phase === 'signed_out') return S.login.title;
    switch (route.name) {
      case 'paper': {
        const known = live.jobOfArxiv(route.ref) ?? arxiv.items.find((one) => one.arxiv_id === route.ref.replace(/v\d+$/, ''));
        return known ? paperOf(tex('paper' in known ? known.paper.title : known.title)) : route.ref;
      }
      case 'job':
      case 'read': {
        const job = live.byId(route.job);
        return job ? paperOf(tex(job.paper.title)) : S.nav.library;
      }
      case 'not_found':
        return S.notFound.title;
      default:
        return S.nav[route.name];
    }
  });
  // The tab shows the progress. A hidden tab gets no news, so it shows none instead of an old number.
  const pct = $derived(live.running && !live.asleep ? percent(live.running.done_bytes, live.running.total_bytes) : null);
  const progress = $derived(pct == null ? '' : `${pct}% · `);

  function onkeydown(event: KeyboardEvent) {
    if (event.key.toLowerCase() !== 'k' || !(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return;
    if (session.phase !== 'signed_in') return;
    event.preventDefault();
    if (!confirm.request) palette = !palette;
  }
</script>

<svelte:head><title>{progress}{S.app.titleOf(pageName)}</title></svelte:head>
<svelte:window {onkeydown} />

{#if session.phase === 'checking'}
  <div class="flex min-h-dvh flex-col items-center justify-center gap-4" role="status">
    <span class="animate-pulse"><Logo size={56} /></span>
    <span class="text-ink-3">{S.app.checking}</span>
  </div>
{:else if session.phase === 'unreachable'}
  <main class="flex min-h-dvh items-center justify-center" role="alert">
    <EmptyState tone="error" title={S.app.unreachableTitle} text={S.app.unreachableText}>
      <button type="button" class="btn btn-primary" onclick={() => session.start()}>{S.app.retryNow}</button>
    </EmptyState>
  </main>
{:else if session.phase === 'signed_out'}
  <Login />
{:else}
  <a href="#main" class="skip btn btn-primary" onclick={(event) => { event.preventDefault(); document.getElementById('main')?.focus(); }}>{S.app.skip}</a>
  {#if route.name === 'read'}
    <!-- The reader has the whole window. PDF.js is large, so it loads only here. -->
    <main id="main" tabindex="-1">
      {#await import('./pages/Reader.svelte')}
        <div class="reader flex h-dvh items-center justify-center gap-3" role="status"><Spinner size={20} />{S.reader.loading}</div>
      {:then { default: Reader }}
        {#key route.job}<Reader jobId={route.job} />{/key}
      {:catch}
        <EmptyState tone="error" title={S.errors.byCode.offline!.title} text={S.errors.byCode.offline!.text}>
          <button type="button" class="btn btn-primary" onclick={() => location.reload()}>{S.common.retry}</button>
        </EmptyState>
      {/await}
    </main>
  {:else}
    <Shell onpalette={() => (palette = true)}>
      <main id="main" tabindex="-1" class="pb-15 md:pb-0">
        <Banners />
        {#if route.name === 'discover'}
          <Discover />
        {:else if route.name === 'paper'}
          {#key route.ref}<PaperPage ref={route.ref} />{/key}
        {:else if route.name === 'job'}
          {#key route.job}<PaperPage jobId={route.job} />{/key}
        {:else if route.name === 'import'}
          <Import />
        {:else if route.name === 'downloads'}
          <Downloads />
        {:else if route.name === 'library'}
          <Library />
        {:else if route.name === 'settings'}
          <Settings />
        {:else}
          <NotFound />
        {/if}
      </main>
    </Shell>
  {/if}
  {#if palette}<Palette onclose={() => (palette = false)} />{/if}
{/if}

<ConfirmDialog />
<Toasts />
<div class="sr-only" aria-live="polite" aria-atomic="true" data-testid="announcer">{toasts.announcement}</div>

<style>
  .skip {
    position: fixed;
    top: 0.75rem;
    left: 0.75rem;
    z-index: 60;
  }
  .skip:not(:focus) {
    transform: translateY(-200%);
  }
</style>
