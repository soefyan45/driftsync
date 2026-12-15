<script>
  // The "Drift" mark: three waves moving right, the last one arriving.
  // Same drawing as src-tauri/icons/icon.svg; below 32 px the top wave is dropped.
  let { size = 34 } = $props();
  const small = $derived(size < 32);
</script>

<svg width={size} height={size} viewBox="0 0 160 160" aria-label="driftsync" role="img" class="icon">
  <rect width="160" height="160" rx="36" fill="#2F6FDB" />
  <g fill="none" stroke-linecap="round" stroke-width={small ? 16 : 11}>
    {#if small}
      <path d="M 34 62 Q 58 44 80 62 T 126 62" stroke="#C1D4F4" />
      <path d="M 34 102 Q 58 84 80 102 L 106 102" stroke="#FFFFFF" />
    {:else}
      <path d="M 36 56 Q 58 40 80 56 T 124 56" stroke="#82A9E9" />
      <path d="M 36 80 Q 58 64 80 80 T 124 80" stroke="#C1D4F4" />
      <path d="M 36 104 Q 58 88 80 104 L 110 104" stroke="#FFFFFF" />
    {/if}
  </g>
  {#if small}
    <path d="M 132 102 L 104 82 L 104 122 Z" fill="#FFFFFF" />
  {:else}
    <path d="M 127 104 L 109 92 L 109 116 Z" fill="#FFFFFF" stroke="#FFFFFF" stroke-width="4" stroke-linejoin="round" />
  {/if}
</svg>
