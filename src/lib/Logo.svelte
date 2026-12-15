<script>
  // driftsync logo: a whale tail under a cloud, entering a deep-sea blue. Same drawing
  // as src-tauri/icons/icon.svg; below 32 px the simplified icon-small.svg version.
  let { size = 34 } = $props();
  const small = $derived(size < 32);
  // Unique gradient id per instance (several logos can be on one page).
  const gid = `sea-${Math.random().toString(36).slice(2, 8)}`;
</script>

<svg width={size} height={size} viewBox="0 0 160 160" aria-label="driftsync" role="img" class="icon">
  <defs>
    <linearGradient id={gid} x1="0" y1="0" x2="0" y2="160" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#1D5FB8" />
      <stop offset="0.55" stop-color="#123F86" />
      <stop offset="1" stop-color="#081C3F" />
    </linearGradient>
  </defs>
  <rect width="160" height="160" rx="36" fill="url(#{gid})" />
  {#if small}
    <g fill="#FFFFFF">
      <circle cx="58" cy="46" r="13" />
      <circle cx="80" cy="36" r="20" />
      <circle cx="102" cy="45" r="14" />
      <rect x="58" y="40" width="44" height="19" />
      <path d="M 80 96 C 75 86 60 77 32 70 C 38 90 55 101 71 105 L 70.5 112 Q 80 110 89.5 112 L 89 105 C 105 101 122 90 128 70 C 100 77 85 86 80 96 Z" />
    </g>
    <path d="M 28 126 Q 41.5 117 55 126 T 80 126 T 105 126 T 132 126" fill="none" stroke="#FFFFFF" stroke-linecap="round" stroke-width="12" />
  {:else}
    <g fill="#FFFFFF">
      <circle cx="62" cy="46" r="10" />
      <circle cx="80" cy="38" r="16" />
      <circle cx="98" cy="45" r="11" />
      <rect x="62" y="40" width="36" height="16" />
      <path d="M 80 90 C 76 82 64 74 42 68 C 47 84 60 94 73 98 L 72.5 103.5 Q 80 101.5 87.5 103.5 L 87 98 C 100 94 113 84 118 68 C 96 74 84 82 80 90 Z" />
    </g>
    <g fill="none" stroke="#FFFFFF" stroke-linecap="round" stroke-width="7">
      <path d="M 30 114 Q 40 108 50 114 T 70 114 T 90 114 T 110 114 T 130 114" />
      <path d="M 50 130 Q 60 136 70 130 T 90 130 T 110 130" />
    </g>
  {/if}
</svg>
