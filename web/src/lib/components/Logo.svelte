<script lang="ts">
  // The PIDS mark: a sheet of paper. Its lines of text are lines of a spectrum, and the sun stands in its corner.
  let { size = 28 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 32 32" fill="none" aria-hidden="true" class="shrink-0">
  <path
    d="M8 3.5h8.2a6.6 6.6 0 0 0 8.8 8.8V26a2.5 2.5 0 0 1-2.5 2.5H8A2.5 2.5 0 0 1 5.5 26V6A2.5 2.5 0 0 1 8 3.5Z"
    fill="var(--surface)"
    stroke="var(--ink)"
    stroke-width="1.7"
  />
  <circle cx="23.8" cy="7.2" r="4.7" fill="var(--sun)" />
  <g stroke-width="2.6" stroke-linecap="round">
    <path d="M10 13.5h6" stroke="oklch(var(--hue-solid) 29)" />
    <path d="M10 18.3h10.5" stroke="oklch(var(--hue-solid) 150)" />
    <path d="M10 23.1h8" stroke="oklch(var(--hue-solid) 255)" />
  </g>
</svg>
