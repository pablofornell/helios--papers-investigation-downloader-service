<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Minus from '@lucide/svelte/icons/minus';
  import X from '@lucide/svelte/icons/x';
  import { api, ApiError } from '../api/client';
  import type { StorageTest } from '../api/types';
  import { bytes } from '../format';
  import { confirm } from '../state/confirm.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { explain, S } from '../strings';
  import Notice from './Notice.svelte';
  import Spinner from './Spinner.svelte';

  // Choose, test, initialize and use the paper folder on the server.
  let {
    saved,
    placeholder,
    hint,
    stale = false,
    onuse,
  }: {
    /** The folder that the server uses now. */
    saved: string | null;
    placeholder: string;
    hint: string;
    /** The folder in use must be saved again. */
    stale?: boolean;
    onuse: (path: string) => Promise<void>;
  } = $props();

  const T = S.settings;

  let path = $state('');
  let edited = false;
  let result = $state.raw<StorageTest | null>(null);
  let problem = $state.raw<ApiError | null>(null);
  let working = $state<'test' | 'initialize' | 'use' | null>(null);

  $effect(() => {
    const value = saved;
    if (!edited) path = value ?? '';
  });

  const trimmed = $derived(path.trim().replace(/(.)\/+$/, '$1'));
  const tested = $derived(result && result.path.replace(/(.)\/+$/, '$1') === trimmed ? result : null);
  const inUse = $derived(Boolean(saved) && trimmed === saved);
  const usable = $derived(Boolean(tested?.exists && tested.writable));
  const step = $derived(!trimmed ? 0 : !usable ? 1 : !tested?.initialized ? 2 : inUse ? 4 : 3);

  async function run(kind: 'test' | 'initialize' | 'use', task: () => Promise<void>) {
    working = kind;
    problem = null;
    try {
      await task();
    } catch (error) {
      if (!(error instanceof ApiError)) throw error;
      problem = error;
    } finally {
      working = null;
    }
  }

  const test = (event?: SubmitEvent) => {
    event?.preventDefault();
    if (!trimmed || working) return;
    void run('test', async () => {
      result = null;
      const asked = trimmed;
      result = await api.testStorage(asked);
      // The server answers with the path in its short form, without `//` or `/./`.
      if (trimmed === asked && asked !== result.path) path = result.path;
    });
  };

  async function initialize() {
    if (!tested) return;
    const target = trimmed;
    const ok = await confirm.ask({
      title: T.initTitle,
      paragraphs: [T.initText, T.initWhy, T.initSafe],
      code: target,
      warning: tested.is_network ? undefined : T.initLocal,
      confirmLabel: T.initConfirm,
    });
    if (!ok) return;
    await run('initialize', async () => {
      result = await api.initializeStorage(target);
      toasts.show({ kind: 'ok', title: T.initDone });
    });
  }

  const use = () =>
    run('use', async () => {
      await onuse(trimmed);
      edited = false;
    });
</script>

{#snippet mark(good: boolean, texts: [string, string], soft = false)}
  <li class="flex items-center gap-2">
    {#if good}<Check size={17} strokeWidth={2.6} class="shrink-0 text-ok" aria-hidden="true" />
    {:else if soft}<Minus size={17} strokeWidth={2.6} class="shrink-0 text-sun-ink" aria-hidden="true" />
    {:else}<X size={17} strokeWidth={2.6} class="shrink-0 text-danger" aria-hidden="true" />{/if}
    <span class={good ? '' : 'font-semibold'}>{texts[good ? 0 : 1]}</span>
  </li>
{/snippet}

<ol class="mt-6 grid grid-cols-4 gap-1.5" aria-label={T.stepsLabel} data-testid="steps">
  {#each T.steps as label, i (label)}
    <li aria-current={step === i ? 'step' : undefined} class={['border-t-3 pt-1.5 text-sm', i < step ? 'border-ink-3 text-ink-2' : i === step ? 'border-ink font-semibold' : 'border-line text-ink-3']}>
      {label}{#if i < step}<span class="sr-only"> {T.stepDone}</span>{/if}
    </li>
  {/each}
</ol>

<form class="mt-4" onsubmit={test}>
  <label class="font-semibold" for="path">{T.path}</label>
  <div class="mt-1.5 flex flex-wrap gap-2">
    <input id="path" class="input min-w-0 flex-1 basis-60 font-mono text-sm!" bind:value={path} oninput={() => { edited = true; problem = null; }} {placeholder} aria-describedby="path-hint path-problem" aria-invalid={problem ? 'true' : undefined} autocomplete="off" autocapitalize="off" spellcheck="false" />
    <div class="flex gap-2 max-sm:w-full">
      <button type="submit" class="btn min-h-10 max-sm:flex-1 {step === 1 ? 'btn-primary' : ''}" disabled={!trimmed || working !== null}>{#if working === 'test'}<Spinner size={16} />{T.testing}{:else}{T.test}{/if}</button>
    </div>
  </div>
  <p id="path-hint" class="mt-1.5 text-sm text-ink-3">{hint}</p>
  <div id="path-problem" role="alert">
    {#if problem}
      {@const known = explain(problem.code)}
      <p class="mt-2 text-danger"><span class="font-semibold">{known.title}.</span> {known.text}</p>
      {#if problem.message && problem.code !== 'offline' && problem.code !== 'path_not_allowed'}<p class="mt-1 font-mono text-xs text-ink-2 [overflow-wrap:anywhere]">{problem.message}</p>{/if}
    {/if}
  </div>
</form>

<div aria-live="polite">
  {#if tested}
    <div class="mt-4 rounded-card border border-line bg-sunk px-4 py-3.5" data-testid="test-result">
      <h3 class="sr-only">{T.resultFor(tested.path)}</h3>
      <div class="grid gap-x-8 gap-y-3 sm:grid-cols-2">
        <ul class="space-y-1.5">
          {@render mark(tested.exists, T.checks.exists)}
          {#if tested.exists}
            {@render mark(tested.writable, T.checks.writable)}
            {@render mark(tested.is_network, T.checks.network, true)}
            {@render mark(tested.initialized, T.checks.initialized, true)}
          {/if}
        </ul>
        {#if tested.exists}
          <dl class="nums space-y-1.5 text-sm">
            <div class="flex justify-between gap-4"><dt class="text-ink-2">{T.filesystem}</dt><dd class="font-mono text-xs leading-5">{tested.filesystem ?? T.unknown}</dd></div>
            <div class="flex justify-between gap-4"><dt class="text-ink-2">{T.space}</dt><dd class="text-right">{tested.free_bytes != null && tested.total_bytes != null ? T.freeOf(bytes(tested.free_bytes), bytes(tested.total_bytes)) : T.unknown}</dd></div>
          </dl>
        {:else}
          <p class="text-sm text-ink-2">{T.missingHint}</p>
        {/if}
      </div>
      {#if tested.message}<p class="mt-3 border-t border-line pt-2.5 font-mono text-xs text-ink-2 [overflow-wrap:anywhere]">{tested.message}</p>{/if}
    </div>
    {#if tested.exists && !tested.is_network}
      <div class="mt-3"><Notice tone="warn" title={T.localTitle}><p>{T.localText}</p></Notice></div>
    {/if}
  {/if}
</div>

{#if tested && usable}
  <div class="mt-4 flex flex-wrap items-center gap-3">
    {#if !tested.initialized}
      <button type="button" class="btn btn-primary" disabled={working !== null} onclick={initialize}>{#if working === 'initialize'}<Spinner size={16} />{/if}{T.initialize}</button>
    {:else if !inUse || stale}
      <button type="button" class="btn btn-primary" disabled={working !== null} onclick={use}>{#if working === 'use'}<Spinner size={16} />{T.using}{:else}{T.use}{/if}</button>
    {:else}
      <p class="flex items-center gap-2 font-semibold text-ok"><CircleCheck size={18} aria-hidden="true" />{T.inUse}</p>
    {/if}
  </div>
{/if}
