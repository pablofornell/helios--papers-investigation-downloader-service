<script lang="ts">
  import type { Paper } from '../api/types';
  import { FIELDS } from '../arxiv';
  import { signatureOf } from '../signature';

  // Sunlight goes through a prism. With a paper, the light has the colors of that paper and lands on its signature,
  // which stands at the right edge. Without one, it is the whole spectrum.
  let {
    paper = null,
    value = 1,
    active = true,
    class: extra = '',
  }: { paper?: Paper | null; value?: number | null; active?: boolean; class?: string } = $props();

  const RAYS = 18;
  const SPLIT = 4;

  const rays = $derived.by(() => {
    const segments = paper ? signatureOf(paper).segments : null;
    return Array.from({ length: RAYS }, (_, i) => {
      const at = (i + 0.5) / RAYS;
      const segment = segments?.find((one) => at < one.to);
      const hue = segments
        ? segment?.hue == null
          ? null
          : segment.hue - 9 + (18 * (at - segment.from)) / (segment.to - segment.from)
        : FIELDS[0]!.hue + at * (FIELDS.at(-1)!.hue - FIELDS[0]!.hue);
      const from = 50 - SPLIT / 2 + (SPLIT * i) / RAYS;
      return {
        points: `0,${from} 100,${(100 * i) / RAYS} 100,${(100 * (i + 1)) / RAYS + 0.3} 0,${from + SPLIT / RAYS}`,
        fill: hue == null ? 'var(--sig-line-none)' : `oklch(var(--ray) ${hue.toFixed(0)})`,
        lit: active && (value == null || at <= value),
      };
    });
  });
</script>

<div class="scene {extra}" class:resting={!active} aria-hidden="true">
  <svg class="beam" viewBox="0 0 100 100" preserveAspectRatio="none"><polygon points="0,76 100,49 100,51.500 0,81" /></svg>
  <svg class="fan" viewBox="0 0 100 100" preserveAspectRatio="none">
    {#each rays as ray, i (i)}<polygon points={ray.points} fill={ray.fill} class:lit={ray.lit} />{/each}
  </svg>
  <span class="sun"></span>
  <svg class="prism" width="112" height="98" viewBox="0 0 112 98" fill="none">
    <path d="M56 4 108 94H4Z" class="glass" />
    <path d="M30 49 82 44v10Z" class="inside" />
    <path d="M56 4 108 94H4Z" class="edge" />
  </svg>
</div>

<style>
  .scene {
    --ray: 0.8 0.125;
    --x: 34%;
    position: relative;
    overflow: hidden;
    min-height: 8rem;
    forced-color-adjust: none;
  }
  :global([data-theme='dark']) .scene {
    --ray: 0.74 0.155;
  }
  .sun {
    position: absolute;
    top: 78.5%;
    left: 0;
    width: 3.5rem;
    height: 3.5rem;
    border-radius: 50%;
    background: var(--sun);
    transform: translate(-50%, -50%);
    transition: opacity 500ms;
  }
  .beam,
  .fan {
    position: absolute;
    top: 0;
    height: 100%;
  }
  /* The light meets each face of the prism in its middle: 26 px from the center. */
  .beam {
    left: 0;
    width: calc(var(--x) - 26px);
    fill: var(--sun);
    opacity: 0.55;
    transition: opacity 500ms;
  }
  .fan {
    left: calc(var(--x) + 26px);
    width: calc(100% - var(--x) - 26px);
  }
  .fan polygon {
    opacity: 0.1;
    transition: opacity 500ms;
  }
  .fan polygon.lit {
    opacity: 0.78;
  }
  :global([data-theme='dark']) .fan polygon.lit {
    opacity: 0.5;
  }
  .prism {
    position: absolute;
    top: 50%;
    left: var(--x);
    transform: translate(-50%, -50%);
  }
  .glass {
    fill: color-mix(in oklab, var(--surface) 72%, transparent);
  }
  .inside {
    fill: var(--sun);
    opacity: 0.4;
  }
  .edge {
    stroke: var(--ink);
    stroke-width: 1.75;
    stroke-linejoin: round;
  }
  .resting .sun {
    opacity: 0.35;
  }
  .resting .beam {
    opacity: 0.14;
  }
  .resting .inside {
    opacity: 0;
  }
  .resting .edge {
    stroke: var(--ink-3);
  }
</style>
