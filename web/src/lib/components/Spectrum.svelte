<script lang="ts">
  import { FIELDS } from '../arxiv';
  import { href } from '../state/router.svelte';
  import { S } from '../strings';

  // The way in by field of science: the light of the search box opens into the twenty fields of arXiv.
  const edges = FIELDS.map((field, i) => ({
    from: i ? (FIELDS[i - 1]!.hue + field.hue) / 2 : field.hue - 5,
    to: i < FIELDS.length - 1 ? (field.hue + FIELDS[i + 1]!.hue) / 2 : field.hue + 5,
  }));
  const n = FIELDS.length;
</script>

<section aria-labelledby="fields-title">
  <svg class="fan block h-14 w-full max-md:hidden" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
    {#each FIELDS as field, i (field.id)}
      <polygon points="{46 + (8 * i) / n},0 {46 + (8 * (i + 1)) / n},0 {(100 * (i + 1)) / n + 0.05},100 {(100 * i) / n},100" fill="oklch(var(--hue-band) {field.hue})" />
    {/each}
  </svg>
  <h2 id="fields-title" class="section-title mt-8 mb-2 md:sr-only">{S.discover.fieldsTitle}</h2>
  <ul class="band">
    {#each FIELDS as field, i (field.id)}
      <li class="hued" style:--h={field.hue}>
        <a
          href={href.discover({ category: field.id, sort: 'submitted' })}
          class="slit"
          style:--from={edges[i]!.from}
          style:--to={edges[i]!.to}
          title={field.name}
        >
          <span class="name">{field.short}</span>
          <span class="code" aria-hidden="true">{field.id}</span>
        </a>
      </li>
    {/each}
  </ul>
  <p class="mt-2.5 text-sm text-ink-3">{S.discover.fieldsHint}</p>
</section>

<style>
  .fan {
    opacity: 0.55;
    -webkit-mask-image: linear-gradient(transparent, #000 90%);
    mask-image: linear-gradient(transparent, #000 90%);
  }
  .band {
    display: grid;
    grid-auto-flow: column;
    grid-template-rows: repeat(10, 2.75rem);
    grid-template-columns: 1fr 1fr;
    overflow: hidden;
    border-radius: 4px;
  }
  li {
    display: flex;
    min-width: 0;
  }
  .slit {
    position: relative;
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    min-width: 0;
    padding: 0 0.75rem;
    background: linear-gradient(to bottom, oklch(var(--hue-band) var(--from)), oklch(var(--hue-band) var(--to)));
    color: var(--hued-ink);
    forced-color-adjust: none;
  }
  .slit:focus-visible {
    z-index: 1;
    outline: 2px solid var(--ink);
    outline-offset: -3px;
  }
  .name {
    overflow: hidden;
    font-family: var(--font-serif);
    font-size: 0.9375rem;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .code {
    font-size: 0.75rem;
    white-space: nowrap;
  }
  .slit:hover .name {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  @media (width < 26rem) {
    .code {
      display: none;
    }
  }
  @media (width >= 48rem) {
    .band {
      grid-template-rows: none;
      grid-template-columns: repeat(20, minmax(0, 1fr));
    }
    .slit {
      flex-direction: column;
      align-items: center;
      justify-content: flex-start;
      height: 17rem;
      padding: 0.875rem 0;
      background: linear-gradient(to right, oklch(var(--hue-band) var(--from)), oklch(var(--hue-band) var(--to)));
    }
    /* The lines between the fields are lines of the spectrum. */
    li + li .slit::before {
      content: '';
      position: absolute;
      inset: 0 auto 0 0;
      width: 1px;
      background: oklch(var(--sig-line) var(--from));
      opacity: 0.4;
    }
    .name,
    .code {
      writing-mode: vertical-rl;
    }
    .name {
      font-size: 1.0625rem;
    }
    .code {
      margin-top: auto;
      opacity: 0.9;
    }
    .slit:hover {
      background: oklch(var(--hue-solid) var(--h));
      color: var(--bg);
    }
    .slit:hover .name {
      text-decoration: none;
    }
  }
</style>
