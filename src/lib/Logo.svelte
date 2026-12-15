<script>
  // driftsync logo: a whale tail under a cloud. Same drawing as
  // src-tauri/icons/icon.svg; below 32 px the simplified icon-small.svg version.
  let { size = 34 } = $props();
  const small = $derived(size < 32);
</script>

<svg width={size} height={size} viewBox="0 0 160 160" aria-label="driftsync" role="img" class="icon">
  <rect width="160" height="160" rx="36" fill="#2F6FDB" />
  {#if small}
    <g fill="#FFFFFF">
      <circle cx="64" cy="46" r="15" />
      <circle cx="84" cy="38" r="19" />
      <circle cx="101" cy="48" r="13" />
      <rect x="50" y="44" width="62" height="18" rx="9" />
      <path d="M 80 92 C 72 82 56 78 34 68 C 36 88 52 99 69 101 L 70 114 L 90 114 L 91 101 C 108 99 124 88 126 68 C 104 78 88 82 80 92 Z" />
    </g>
    <path d="M 30 124 Q 42.5 114 55 124 T 80 124 T 105 124 T 130 124" fill="none" stroke="#FFFFFF" stroke-linecap="round" stroke-width="12" />
  {:else}
    <g fill="#FFFFFF">
      <circle cx="66" cy="47" r="12" />
      <circle cx="82" cy="39" r="16" />
      <circle cx="97" cy="48" r="11" />
      <rect x="54" y="45" width="54" height="14" rx="7" />
      <path d="M 80 89 C 73 79 58 76 40 68 C 42 85 56 95 71 97 L 72 108 L 88 108 L 89 97 C 104 95 118 85 120 68 C 102 76 87 79 80 89 Z" />
    </g>
    <g fill="none" stroke="#FFFFFF" stroke-linecap="round" stroke-width="7">
      <path d="M 34 114 Q 45.5 108 57 114 T 80 114 T 103 114 T 126 114" />
      <path d="M 48 130 Q 59 124 70 130 T 92 130 T 114 130" />
    </g>
  {/if}
</svg>
