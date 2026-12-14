<script lang="ts">
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import ExternalLink from '@lucide/svelte/icons/external-link';
  import { href } from '../state/router.svelte';
  import { scholarUrl } from '../state/search.svelte';
  import { S } from '../strings';

  // Scholar without a key. This is a normal way to work, not an error.
  let { text, from, to }: { text: string; from: string; to: string } = $props();
  const T = S.scholar;
  const url = $derived(text.trim() ? scholarUrl({ q: text.trim(), from, to }) : 'https://scholar.google.com/');
</script>

<section class="mt-8" aria-labelledby="scholar-title" data-testid="scholar-path">
  <h2 id="scholar-title" class="title max-w-2xl text-2xl text-balance">{T.title}</h2>
  <p class="prose mt-2 max-w-2xl text-[1.0625rem] leading-7 text-ink-2">{T.why}</p>

  <div class="mt-7 grid gap-x-10 gap-y-8 lg:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
    <div>
      <h3 class="section-title">{T.freeTitle}</h3>
      <ol class="mt-3 border-t border-line">
        {#each T.steps as step, i (step.title)}
          <li class="grid grid-cols-[2.25rem_minmax(0,1fr)] items-start gap-y-2 border-b border-line py-4 sm:grid-cols-[2.25rem_minmax(0,1fr)_auto] sm:gap-x-4">
            <span class="nums title text-2xl leading-6 text-ink-3" aria-hidden="true">{i + 1}</span>
            <div><p class="font-semibold">{step.title}</p><p class="text-ink-2">{step.text}</p></div>
            {#if i === 0}
              <a class="btn btn-primary max-sm:col-start-2 max-sm:justify-self-start" href={url} target="_blank" rel="noopener noreferrer">{text.trim() ? T.openSearch : T.openSite}<ExternalLink size={15} aria-hidden="true" /><span class="sr-only"> {S.common.newTab}</span></a>
            {:else if i === 2}
              <a class="btn max-sm:col-start-2 max-sm:justify-self-start" href={href.import()}>{T.toImport}<ArrowRight size={15} aria-hidden="true" /></a>
            {/if}
          </li>
        {/each}
      </ol>
    </div>
    <div>
      <h3 class="section-title">{T.keyTitle}</h3>
      <div class="mt-3 border-t border-line pt-4">
        <p class="text-ink-2">{T.keyText}</p>
        <a class="btn mt-4" href={href.settings('scholar')}>{T.toSettings}</a>
      </div>
    </div>
  </div>
</section>
