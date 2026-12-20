<script lang="ts">
  import { S } from '../strings';

  // A search can take some seconds, because arXiv allows one question every 3 seconds. Say so, and stay calm: a card
  // is punched, one hole after the other. Without motion, the card stands still and the words say the rest.
  let { source, oncancel }: { source: 'arxiv' | 'scholar'; oncancel: () => void } = $props();
  let seconds = $state(0);
  $effect(() => {
    const timer = setInterval(() => (seconds += 1), 1000);
    return () => clearInterval(timer);
  });
  const holes = Array.from({ length: 7 }, (_, i) => i);
</script>

<div data-testid="waiting">
  <div class="flex flex-wrap items-center gap-x-5 gap-y-3 border-b border-line py-5">
    <svg width="88" height="44" viewBox="0 0 88 44" class="shrink-0" aria-hidden="true">
      <rect x="1" y="5" width="86" height="38" rx="3" class="card-face" />
      {#each holes as i (i)}
        <circle cx={11 + i * 11} cy="12" r="2.6" class="hole" />
        <path d="M{8.4 + i * 11} 4.5V12a2.6 2.6 0 0 0 5.2 0V4.5Z" class="notch" style:--i={i} />
      {/each}
      <rect x="8" y="21" width="72" height="1.5" rx="0.75" class="rule" />
      <rect x="8" y="28" width="52" height="1.5" rx="0.75" class="line" />
      <rect x="8" y="34" width="36" height="1.5" rx="0.75" class="line" />
    </svg>
    <div class="min-w-0 flex-1 basis-60" role="status">
      <p class="font-semibold">{S.waiting.title[source]}</p>
      <p class="text-sm text-ink-2">{seconds >= 8 ? S.waiting.long[source] : S.waiting.text[source]}</p>
    </div>
    <button type="button" class="btn btn-sm" onclick={oncancel}>{S.waiting.stop}</button>
  </div>
  <div aria-hidden="true">
    {#each [82, 64, 91, 73] as width (width)}
      <div class="border-b border-line py-5">
        <div class="space-y-2.5"><div class="skeleton h-5" style:width="{width}%"></div><div class="skeleton h-3.5 w-1/2"></div><div class="skeleton h-3.5 w-1/3"></div></div>
      </div>
    {/each}
  </div>
</div>

<style>
  .card-face {
    fill: var(--surface);
    stroke: var(--line-strong);
  }
  .hole {
    fill: var(--hole);
    stroke: var(--hole-rim);
    stroke-width: 1;
  }
  .notch {
    fill: var(--notch);
    opacity: 0;
    animation: punch 2.8s ease-in-out infinite;
    animation-delay: calc(var(--i) * 260ms);
  }
  .rule {
    fill: var(--stamp);
    opacity: 0.55;
  }
  .line {
    fill: var(--line-strong);
  }
  @keyframes punch {
    0%,
    8% {
      opacity: 0;
    }
    18%,
    62% {
      opacity: 1;
    }
    78%,
    100% {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .notch {
      animation: none;
    }
    .notch:nth-of-type(3n + 1) {
      opacity: 1;
    }
  }
</style>
