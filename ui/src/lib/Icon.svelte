<script>
  // Minimal modern line icons (Lucide-style, ISC-spirit originals), 24×24,
  // stroked with currentColor. Add names here as needed.
  export let name;
  export let size = 18;

  const paths = {
    plus: ["M12 5v14", "M5 12h14"],
    monitor: ["M3 4h18v12H3z", "M8 20h8", "M12 16v4"],
    lock: ["M5 11h14v10H5z", "M8 11V7a4 4 0 0 1 8 0v4"],
    zap: ["M13 2 4 14h7l-1 8 9-12h-7l1-8z"],
    swap: ["M7 4 3 8l4 4", "M3 8h14", "M17 20l4-4-4-4", "M21 16H7"],
    settings: [
      "M3 6h11", "M18 6h3", "M3 12h3", "M10 12h11", "M3 18h7", "M14 18h7",
      "M16 4v4", "M8 10v4", "M12 16v4",
    ],
    more: ["M5 12h.01", "M12 12h.01", "M19 12h.01"],
    layers: ["M12 2 2 7l10 5 10-5-10-5z", "M2 12l10 5 10-5", "M2 17l10 5 10-5"],
    "chevron-left": ["M15 6l-6 6 6 6"],
    "chevron-right": ["M9 6l6 6-6 6"],
    terminal: ["M4 17l6-6-6-6", "M12 19h8"],
  };

  $: d = paths[name] || [];
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#each d as p}<path d={p} />{/each}
</svg>
