<script lang="ts">
  import Eye from '@lucide/svelte/icons/eye';
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import { onDestroy, tick } from 'svelte';
  import { ApiError } from '../lib/api/client';
  import Logo from '../lib/components/Logo.svelte';
  import DrawerScene from '../lib/components/DrawerScene.svelte';
  import Spinner from '../lib/components/Spinner.svelte';
  import { session } from '../lib/state/session.svelte';
  import { S } from '../lib/strings';

  let password = $state('');
  let visible = $state(false);
  let busy = $state(false);
  let problem = $state<string | null>(null);
  let wait = $state(0);
  let input: HTMLInputElement;
  let timer: ReturnType<typeof setInterval> | undefined;

  onDestroy(() => clearInterval(timer));

  $effect(() => {
    input.focus();
  });

  function hold(seconds: number) {
    wait = seconds;
    clearInterval(timer);
    timer = setInterval(() => {
      wait -= 1;
      if (wait <= 0) {
        clearInterval(timer);
        problem = null;
      }
    }, 1000);
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || wait > 0) return;
    if (!password) {
      problem = S.login.empty;
      input.focus();
      return;
    }
    busy = true;
    problem = null;
    try {
      await session.login(password);
    } catch (error) {
      if (!(error instanceof ApiError)) throw error;
      if (error.code === 'invalid_password') problem = S.login.wrong;
      else if (error.code === 'rate_limited') {
        const seconds = error.retryAfter ?? 60;
        problem = S.login.limited(seconds);
        hold(seconds);
      } else if (error.code === 'offline') problem = S.login.offline;
      else problem = S.login.other(error.message);
      busy = false;
      await tick();
      input.select();
    } finally {
      busy = false;
    }
  }
</script>

<!-- One index card in the middle of the page. Wide: the catalogue on its left half, the form on its right. -->
<main class="grid min-h-dvh place-items-center px-4 py-8 sm:px-6 sm:py-12">
  <div class="card grid w-full max-w-[26rem] overflow-hidden shadow-pop lg:max-w-[58rem] lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
    <div class="hidden flex-col border-r border-line bg-sunk p-9 lg:flex">
      {@render brand()}
      <DrawerScene active={false} class="mt-8 h-52" />
      <p class="prose mt-8 text-lg leading-7 text-pretty text-ink-2">{S.login.intro}</p>
      <p class="mt-auto pt-8 text-sm text-ink-3">{S.app.module}</p>
    </div>

    <div class="flex flex-col p-6 sm:p-9 lg:justify-center lg:p-12">
      <div class="lg:hidden">
        {@render brand()}
        <p class="prose mt-5 text-[1.0625rem] leading-7 text-pretty text-ink-2">{S.login.intro}</p>
      </div>
      <h1 id="login-title" class="title text-2xl max-lg:mt-7">{S.login.title}</h1>

      {#if session.notice}
        <p role="status" class="mt-4 rounded-ctl border border-info-line bg-info-soft px-3 py-2 text-sm">
          {session.notice === 'expired' ? S.login.expired : S.login.signedOut}
        </p>
      {/if}

      <form class="mt-5" onsubmit={submit} novalidate aria-labelledby="login-title">
        <label class="label" for="password">{S.login.password}</label>
        <div class="relative mt-1.5">
          <input
            bind:this={input}
            bind:value={password}
            id="password"
            name="password"
            type={visible ? 'text' : 'password'}
            class="input min-h-12 pr-12"
            autocomplete="current-password"
            aria-invalid={problem ? 'true' : undefined}
            aria-describedby="login-problem"
          />
          <button type="button" class="btn btn-ghost btn-icon absolute top-1.5 right-1.5" aria-label={visible ? S.login.hide : S.login.show} aria-pressed={visible} onclick={() => (visible = !visible)}>
            {#if visible}<EyeOff size={18} aria-hidden="true" />{:else}<Eye size={18} aria-hidden="true" />{/if}
          </button>
        </div>
        <!-- The text stays still during the countdown, so it is read once. -->
        <p id="login-problem" role="alert" class="mt-2 min-h-6 text-sm text-danger">{problem ?? ''}</p>
        <button type="submit" class="btn btn-primary btn-lg mt-2 w-full" disabled={busy || wait > 0}>
          {#if busy}<Spinner />{S.login.submitting}{:else}{S.login.submit}{#if wait > 0}<span class="nums">({wait})</span>{/if}{/if}
        </button>
      </form>
      <p class="mt-8 text-sm text-ink-3 lg:hidden">{S.app.module}</p>
    </div>
  </div>
</main>

{#snippet brand()}
  <div class="flex items-center gap-3">
    <Logo size={40} />
    <div>
      <p class="title text-[1.75rem] leading-none tracking-tight">{S.app.name}</p>
      <p class="mt-1 text-sm leading-tight text-ink-3">{S.app.fullName}</p>
    </div>
  </div>
{/snippet}
