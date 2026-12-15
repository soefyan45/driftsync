<script>
  // In-app replacement for window.confirm (the WebKitGTK one shows the page URL as title).
  let { message, detail = '', confirmLabel = 'Continue', danger = false, onConfirm, onCancel } = $props();
</script>

<div class="overlay" role="presentation" onclick={(e) => e.target === e.currentTarget && onCancel()}>
  <div class="dialog confirm" role="alertdialog" aria-modal="true">
    <p class="confirm-msg">{message}</p>
    {#if detail}<p class="muted small">{detail}</p>{/if}
    <div class="dialog-actions">
      <span class="spacer"></span>
      <button type="button" onclick={onCancel}>Cancel</button>
      <button type="button" class={danger ? 'danger' : 'primary'} onclick={onConfirm}>{confirmLabel}</button>
    </div>
  </div>
</div>
