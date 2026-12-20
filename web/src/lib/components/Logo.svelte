<script lang="ts">
  // The PIDS mark: an edge-notched index card. A row of holes along the top, one punched open into a notch that
  // points down, and the red line of the card's heading. The card is paper in both themes.
  let { size = 28 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 32 32" fill="none" aria-hidden="true" class="shrink-0">
  <path
    d="M5.5 7H17v1.8l3 3.8 3-3.8V7h3.5A2.5 2.5 0 0 1 29 9.5v15a2.5 2.5 0 0 1-2.5 2.5h-21A2.5 2.5 0 0 1 3 24.5v-15A2.5 2.5 0 0 1 5.5 7Z"
    fill="#fefdf9"
    stroke="#161f30"
    stroke-width="2"
    stroke-linejoin="round"
  />
  <g fill="#161f30"><circle cx="7.5" cy="11" r="1.5" /><circle cx="12" cy="11" r="1.5" /><circle cx="25" cy="11" r="1.5" /></g>
  <rect x="6" y="16" width="20" height="2" rx="1" fill="#b73b20" />
  <rect x="6" y="20" width="13" height="2" rx="1" fill="#161f30" opacity="0.4" />
</svg>
