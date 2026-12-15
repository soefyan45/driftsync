<script>
  let { checked = false, label, onchange } = $props();
</script>

<button type="button" class="toggle" role="switch" aria-checked={checked} onclick={() => onchange?.(!checked)}>
  <span class="track"><span class="knob"></span></span>
  {label}
</button>
