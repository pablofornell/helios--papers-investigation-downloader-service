<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import ExternalLink from '@lucide/svelte/icons/external-link';
  import Eye from '@lucide/svelte/icons/eye';
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import KeyRound from '@lucide/svelte/icons/key-round';
  import { tick, untrack } from 'svelte';
  import { ApiError } from '../api/client';
  import type { Settings } from '../api/types';
  import { confirm } from '../state/confirm.svelte';
  import { session } from '../state/session.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { explain, S } from '../strings';
  import Spinner from './Spinner.svelte';

  let { settings }: { settings: Settings } = $props();

  const T = S.settings;
  const id = $props.id();
  let key = $state('');
  let visible = $state(false);
  let replacing = $state(false);
  let working = $state<'save' | 'remove' | null>(null);
  let problem = $state.raw<ApiError | null>(null);
  let input = $state<HTMLInputElement>();
  let opener = $state<HTMLButtonElement>();

  const source = $derived(settings.scholar_key_set ? (settings.scholar_key_source) : null);
  const open = $derived(replacing || !settings.scholar_key_set);

  function forget() {
    key = '';
    visible = false;
    problem = null;
    replacing = false;
  }

  // A hidden field never keeps a key. The answer to a save can be lost, and the settings show it later.
  $effect(() => {
    if (!open && untrack(() => key)) forget();
  });

  async function replace() {
    replacing = true;
    await tick();
    input?.focus();
  }

  async function stop() {
    forget();
    await tick();
    opener?.focus();
  }

  const told = () => session.settings && JSON.stringify([session.settings.scholar_key_set, session.settings.scholar_key_source, session.settings.scholar_searches_left]);

  function tellSaved() {
    toasts.show({ kind: 'ok', title: T.keySaved });
  }

  async function run(kind: 'save' | 'remove', task: () => Promise<void>) {
    const before = told();
    working = kind;
    problem = null;
    try {
      await task();
      working = null;
      await tick();
      // The control that had the focus may be gone.
      if (!document.activeElement || document.activeElement === document.body) (opener ?? input)?.focus();
    } catch (error) {
      working = null;
      if (!(error instanceof ApiError)) throw error;
      problem = error;
      // The server may have done it after all.
      const lost = error.status === 0 || error.code === 'bad_response';
      if (lost) await session.loadSettings();
      await tick();
      if (lost && kind === 'save' && session.settings?.scholar_key_set && told() !== before) {
        forget();
        tellSaved();
        await tick();
        opener?.focus();
      } else if (kind === 'save') input?.focus();
    }
  }

  function save(event: SubmitEvent) {
    event.preventDefault();
    const typed = key.trim();
    if (!typed || working) return;
    void run('save', async () => {
      await session.saveScholarKey(typed);
      forget();
      tellSaved();
    });
  }

  async function remove() {
    const ok = await confirm.ask({
      title: T.keyRemoveTitle,
      paragraphs: [T.keyRemoveText, T.keyRemoveSite],
      confirmLabel: T.keyRemoveConfirm,
      danger: true,
    });
    if (!ok) return;
    await run('remove', async () => {
      await session.removeScholarKey();
      forget();
      toasts.show({ kind: 'ok', title: T.keyRemoved });
    });
  }
</script>

<section class="card mt-5 overflow-hidden" aria-labelledby="set-scholar" data-testid="scholar-key">
  <header class="card-rule flex flex-wrap items-center justify-between gap-x-6 gap-y-2 px-5 py-4 sm:px-6">
    <h2 id="set-scholar" tabindex="-1" class="title text-xl">{T.scholar}</h2>
    <p class={['state', settings.scholar_key_set ? 'ok' : 'none']} data-testid="key-state">{#if settings.scholar_key_set}<CircleCheck size={14} aria-hidden="true" />{:else}<KeyRound size={14} aria-hidden="true" />{/if}{settings.scholar_key_set ? T.keySet : T.keyMissing}</p>
  </header>
  <div class="px-5 pt-4 pb-6 sm:px-6">
    <p class="max-w-2xl text-ink-2">{!settings.scholar_key_set ? T.keyMissingText : source === 'env' ? T.keyEnvText : T.keySetText}</p>
    {#if settings.scholar_key_set}
      <div class="well mt-4 flex flex-wrap items-center gap-x-6 gap-y-3 px-4 py-3">
        <div class="flex min-w-0 flex-1 basis-56 items-center gap-3">
          <KeyRound size={18} class="shrink-0 text-ok" aria-hidden="true" />
          <div class="min-w-0">
            {#if source}<p class="label-caps">{source === 'ui' ? T.keyFromUi : T.keyFromEnv}</p>{/if}
            <p class="nums text-sm"><span class="text-ink-2">{T.searchesLeft}</span> <span class="font-semibold">{settings.scholar_searches_left?.toLocaleString('en') ?? T.searchesUnknown}</span></p>
          </div>
        </div>
        <div class="flex gap-2 max-sm:w-full">
          <button bind:this={opener} type="button" class="btn max-sm:flex-1" aria-expanded={replacing} aria-controls="{id}-form" disabled={working !== null} onclick={() => (replacing ? void stop() : void replace())}>{source === 'env' ? T.keyUseOther : T.keyReplace}</button>
          {#if source === 'ui'}
            <button type="button" class="btn btn-danger max-sm:flex-1" disabled={working !== null} onclick={remove}>{#if working === 'remove'}<Spinner size={16} />{T.keyRemoving}{:else}{T.keyRemove}{/if}</button>
          {/if}
        </div>
      </div>
    {/if}

    <form id="{id}-form" class={['mt-5', settings.scholar_key_set && 'border-t border-line pt-4']} hidden={!open} onsubmit={save} autocomplete="off" novalidate>
      <label class="font-semibold" for="{id}-key">{settings.scholar_key_set ? T.keyNew : T.keyAdd}</label>
      <div class="mt-1.5 flex flex-wrap gap-2">
        <div class="relative min-w-0 flex-1 basis-64">
          <input
            bind:this={input}
            bind:value={key}
            id="{id}-key"
            type={visible ? 'text' : 'password'}
            class="input pr-11 font-mono text-sm!"
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            data-1p-ignore
            data-lpignore="true"
            readonly={working === 'save'}
            aria-invalid={problem ? 'true' : undefined}
            aria-describedby="{id}-hint {id}-problem"
            oninput={() => (problem = null)}
          />
          <button type="button" class="btn btn-ghost btn-icon btn-sm absolute top-1 right-1" aria-label={visible ? T.keyHide : T.keyShow} aria-pressed={visible} onclick={() => (visible = !visible)}>
            {#if visible}<EyeOff size={17} aria-hidden="true" />{:else}<Eye size={17} aria-hidden="true" />{/if}
          </button>
        </div>
        <div class="flex gap-2 max-sm:w-full">
          {#if settings.scholar_key_set}<button type="button" class="btn min-h-10 max-sm:flex-1" disabled={working !== null} onclick={stop}>{S.common.cancel}</button>{/if}
          <button type="submit" class={['btn min-h-10 max-sm:flex-1', key.trim() && 'btn-primary']} disabled={!key.trim() || working !== null}>{#if working === 'save'}<Spinner size={16} />{T.keySaving}{:else}{T.keySave}{/if}</button>
        </div>
      </div>
      <p id="{id}-hint" class="mt-2 text-sm text-ink-2">
        {T.keyHint} <a class="link whitespace-nowrap" href={T.keyHintUrl} target="_blank" rel="noopener noreferrer">{T.keyHintLink}<ExternalLink size={13} class="ml-1 inline align-[-1px]" aria-hidden="true" /><span class="sr-only"> {S.common.newTab}</span></a>.
        {T.keyStored}
      </p>
    </form>

    <div id="{id}-problem" role="alert">
      {#if problem}
        {@const known = explain(problem.code)}
        <p class="mt-2 text-danger"><span class="font-semibold">{known.title}.</span> {known.text}{#if problem.status !== 0 && problem.code !== 'invalid_key' && open}{' '}{T.keyNotSaved}{/if}</p>
        {#if problem.status !== 0 && problem.message}<p class="mt-1 font-mono text-xs text-ink-2 [overflow-wrap:anywhere]">{problem.message}</p>{/if}
      {/if}
    </div>
  </div>
</section>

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
  .state.none {
    border-color: var(--line-strong);
    background: var(--sunk);
    color: var(--ink-2);
  }
</style>
