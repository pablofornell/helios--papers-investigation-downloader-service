<script lang="ts">
  import { S } from '../strings';

  // A search can take some seconds, because arXiv allows one question every 3 seconds. Say so, and stay calm.
  let { source, oncancel }: { source: 'arxiv' | 'scholar'; oncancel: () => void } = $props();
  let seconds = $state(0);
  $effect(() => {
    const timer = setInterval(() => (seconds += 1), 1000);
    return () => clearInterval(timer);
  });
</script>

<div data-testid="waiting">
  <div class="flex flex-wrap items-center gap-x-5 gap-y-3 border-b border-line py-5">
    <svg width="120" height="36" viewBox="0 0 120 36" class="shrink-0" aria-hidden="true">
      {#each [18, 48, 84, 112, 146, 176, 210, 244, 276, 306] as hue, i (hue)}
        <rect class="line" style:--i={i} x={4 + i * 12} y="2" width="3" height="32" rx="1.5" fill="oklch(var(--hue-solid) {hue})" />
      {/each}
    </svg>
    <div class="min-w-0 flex-1 basis-60" role="status">
      <p class="font-semibold">{S.waiting.title[source]}</p>
      <p class="text-sm text-ink-2">{seconds >= 8 ? S.waiting.long[source] : S.waiting.text[source]}</p>
    </div>
    <button type="button" class="btn btn-sm" onclick={oncancel}>{S.waiting.stop}</button>
  </div>
  <div aria-hidden="true">
    {#each [82, 64, 91, 73] as width (width)}
      <div class="flex gap-5 border-b border-line py-5">
        <div class="skeleton w-3.5"></div>
        <div class="flex-1 space-y-2.5"><div class="skeleton h-5" style:width="{width}%"></div><div class="skeleton h-3.5 w-1/2"></div><div class="skeleton h-3.5 w-1/3"></div></div>
      </div>
    {/each}
  </div>
</div>

<style>
  /* A slow wave of light. Without motion, the lines stand still and the words say the rest. */
  .line {
    opacity: 0.3;
    animation: wave 2.4s ease-in-out infinite;
    animation-delay: calc(var(--i) * 140ms);
  }
  @keyframes wave {
    0%,
    60%,
    100% {
      opacity: 0.25;
    }
    25% {
      opacity: 1;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .line {
      opacity: 0.7;
      animation: none;
    }
  }
</style>
