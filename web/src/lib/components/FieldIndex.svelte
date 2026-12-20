<script lang="ts">
  import { FIELDS } from '../arxiv';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';

  // The way in by field of science: a cabinet with one drawer for each of the twenty fields of arXiv. Each drawer front
  // has a label in a brass holder, with the hue of its field, and a pull below it. A drawer leads to the newest papers
  // there. The columns follow the width of the page, never of the window, and a name may take two lines: it is never cut.
</script>

<section aria-labelledby="fields-title" class="index mt-10">
  <div class="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
    <h2 id="fields-title" class="label-caps">{S.discover.fieldsTitle}</h2>
    <p class="hint">{S.discover.fieldsHint}</p>
  </div>
  <ul class="cabinet mt-3">
    {#each FIELDS as field (field.id)}
      <li class="hued" style:--h={field.hue}>
        <a href={href.discover({ category: field.id, sort: 'submitted' })} class="drawer" title={field.name}>
          <span class="holder">
            <span class="name"><span class="tab" aria-hidden="true"></span><span>{field.short}</span></span>
            <span class="code" aria-hidden="true">{field.id}</span>
          </span>
          <span class="pull" aria-hidden="true"></span>
        </a>
      </li>
    {/each}
  </ul>
</section>

<style>
  .index {
    container-type: inline-size;
  }
  .cabinet {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.375rem;
    padding: 0.375rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-card);
    background: var(--sunk);
  }
  @container (width >= 30rem) {
    .cabinet {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 0.5rem;
      padding: 0.5rem;
    }
  }
  @container (width >= 46rem) {
    .cabinet {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }
  li {
    display: flex;
    min-width: 0;
  }

  /* A drawer front. Under the pointer it comes out a little. */
  .drawer {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    gap: 0.375rem;
    min-width: 0;
    padding: 0.3125rem 0.3125rem 0.4375rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-ctl);
    background: var(--surface);
    box-shadow:
      inset 0 -1px 0 color-mix(in oklab, var(--line) 70%, transparent),
      var(--shadow-ctl);
    transition:
      border-color 120ms,
      box-shadow 160ms,
      transform 160ms;
  }
  .drawer:hover {
    border-color: var(--line-strong);
    box-shadow: var(--shadow-lift);
    transform: translateY(-1px);
  }
  .drawer:active {
    box-shadow: var(--shadow-ctl);
    transform: none;
  }
  .drawer:focus-visible {
    border-radius: var(--radius-ctl);
  }

  /* The label in its brass holder: the name, then the call letters of the field. */
  .holder {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: space-between;
    gap: 0.25rem;
    align-self: stretch;
    min-width: 0;
    padding: 0.375rem 0.375rem 0.3125rem;
    border: 1px solid color-mix(in oklab, var(--brass) 45%, var(--line-strong));
    border-radius: 3px;
    background: var(--bg);
    box-shadow: inset 0 1px 0 color-mix(in oklab, var(--brass) 18%, transparent);
  }
  .name {
    display: flex;
    gap: 0.375rem;
    min-width: 0;
    color: var(--ink);
    font-family: var(--font-serif);
    font-optical-sizing: auto;
    font-size: 0.875rem;
    font-weight: 600;
    line-height: 1.15rem;
    overflow-wrap: break-word;
    text-wrap: balance;
  }
  .tab {
    flex: none;
    width: 0.25rem;
    height: 0.8125rem;
    margin-top: 0.1875rem;
    border-radius: 1px;
    background: var(--hued-solid);
    forced-color-adjust: none;
  }
  .code {
    padding-left: 0.625rem;
    color: var(--ink-3);
    font-family: var(--font-mono);
    font-size: 0.6875rem;
    line-height: 0.875rem;
  }
  @container (width >= 30rem) {
    .drawer {
      gap: 0.4375rem;
      padding: 0.4375rem 0.4375rem 0.5rem;
    }
    .holder {
      padding-inline: 0.5rem;
    }
    .name {
      gap: 0.4375rem;
      font-size: 0.9375rem;
      line-height: 1.25rem;
    }
    .tab {
      height: 0.875rem;
    }
    .code {
      padding-left: 0.6875rem;
    }
  }

  /* The cup pull of a catalogue drawer. */
  .pull {
    flex: none;
    width: 1.75rem;
    height: 0.4375rem;
    border: 1px solid color-mix(in oklab, var(--brass) 80%, var(--ink-3));
    border-top: 0;
    border-radius: 0 0 1rem 1rem;
    background: linear-gradient(color-mix(in oklab, var(--brass) 45%, transparent), color-mix(in oklab, var(--brass) 12%, transparent));
    forced-color-adjust: none;
  }
  .drawer:hover .pull {
    border-color: var(--brass);
  }
</style>
