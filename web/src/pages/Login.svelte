<script lang="ts">
  import Eye from '@lucide/svelte/icons/eye';
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import { onDestroy, tick } from 'svelte';
  import { ApiError } from '../lib/api/client';
  import Logo from '../lib/components/Logo.svelte';
  import PrismScene from '../lib/components/PrismScene.svelte';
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

<!-- Phone: the light above, the form below. Wide: side by side. The fan meets the edge of the form. -->
<main class="grid min-h-dvh grid-rows-[13rem_1fr] lg:grid-cols-[1.15fr_1fr] lg:grid-rows-1">
  <PrismScene class="bg-sunk max-lg:border-b max-lg:border-line" />
  <div class="flex items-start justify-center px-5 py-10 lg:items-center">
    <div class="w-full max-w-sm">
      <div class="flex items-center gap-3.5">
        <Logo size={46} />
        <div>
          <p class="title text-4xl leading-none">{S.app.name}</p>
          <p class="mt-1 text-sm leading-tight text-ink-2">{S.app.fullName}</p>
        </div>
      </div>
      <p class="prose mt-6 text-lg leading-7 text-pretty text-ink-2">{S.login.intro}</p>

      {#if session.notice}
        <p role="status" class="mt-5 rounded-ctl border border-info-line bg-info-soft px-3 py-2">
          {session.notice === 'expired' ? S.login.expired : S.login.signedOut}
        </p>
      {/if}

      <form class="mt-6" onsubmit={submit} novalidate aria-labelledby="login-title">
        <h1 id="login-title" class="sr-only">{S.login.title}</h1>
        <label class="block font-semibold" for="password">{S.login.password}</label>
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
        <p id="login-problem" role="alert" class="mt-2 min-h-6 text-danger">{problem ?? ''}</p>
        <button type="submit" class="btn btn-primary btn-lg mt-3 w-full" disabled={busy || wait > 0}>
          {#if busy}<Spinner />{S.login.submitting}{:else}{S.login.submit}{#if wait > 0}<span class="nums">({wait})</span>{/if}{/if}
        </button>
      </form>
      <p class="mt-8 text-sm text-ink-3">{S.app.module}</p>
    </div>
  </div>
</main>
