<script lang="ts">
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import ExternalLink from '@lucide/svelte/icons/external-link';
  import KeyRound from '@lucide/svelte/icons/key-round';
  import { href } from '../state/router.svelte';
  import { scholarUrl } from '../state/search.svelte';
  import { S } from '../strings';

  // Scholar without a key. This is a normal way to work, not an error.
  let { text, from, to }: { text: string; from: string; to: string } = $props();
  const T = S.scholar;
  const url = $derived(text.trim() ? scholarUrl({ q: text.trim(), from, to }) : 'https://scholar.google.com/');
</script>

<section class="mt-9" aria-labelledby="scholar-title" data-testid="scholar-path">
  <h2 id="scholar-title" class="title max-w-2xl text-2xl text-balance">{T.title}</h2>
  <p class="prose mt-2 max-w-2xl text-[1.0625rem] leading-7 text-ink-2">{T.why}</p>

  <!-- Two ways, as two cards: the free one first, with its three steps. -->
  <div class="mt-7 grid items-start gap-5 lg:grid-cols-[minmax(0,1.55fr)_minmax(0,1fr)]">
    <section class="card min-w-0" aria-labelledby="scholar-free">
      <h3 id="scholar-free" class="card-rule section-title px-5 pt-4 pb-3 sm:px-6">{T.freeTitle}</h3>
      <ol class="divide-y divide-line px-5 sm:px-6">
        {#each T.steps as step, i (step.title)}
          <li class="grid grid-cols-[2rem_minmax(0,1fr)] items-start gap-y-3 py-4 sm:grid-cols-[2rem_minmax(0,1fr)_auto] sm:gap-x-4">
            <span class="nums title text-2xl leading-6 text-ink-3" aria-hidden="true">{i + 1}</span>
            <div><p class="font-semibold">{step.title}</p><p class="mt-0.5 text-sm text-ink-2">{step.text}</p></div>
            {#if i === 0}
              <a class="btn btn-primary max-sm:col-start-2 max-sm:justify-self-start" href={url} target="_blank" rel="noopener noreferrer">{text.trim() ? T.openSearch : T.openSite}<ExternalLink size={15} aria-hidden="true" /><span class="sr-only"> {S.common.newTab}</span></a>
            {:else if i === 2}
              <a class="btn max-sm:col-start-2 max-sm:justify-self-start" href={href.import()}>{T.toImport}<ArrowRight size={15} aria-hidden="true" /></a>
            {/if}
          </li>
        {/each}
      </ol>
    </section>
    <section class="card min-w-0" aria-labelledby="scholar-key">
      <h3 id="scholar-key" class="card-rule section-title flex items-center gap-2.5 px-5 pt-4 pb-3 sm:px-6"><KeyRound size={17} class="shrink-0 text-ink-3" aria-hidden="true" />{T.keyTitle}</h3>
      <div class="px-5 py-4 sm:px-6 sm:pb-5">
        <p class="text-sm text-ink-2">{T.keyText}</p>
        <a class="btn mt-4" href={href.settings('scholar')}>{T.toSettings}<ArrowRight size={15} aria-hidden="true" /></a>
      </div>
    </section>
  </div>
</section>
