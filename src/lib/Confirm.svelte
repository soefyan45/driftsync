<script>
  // In-app confirm dialog (the WebKitGTK one shows the page URL as title).
  import Icon from './Icon.svelte';

  let {
    title,
    message = '',
    path = '',
    icon = 'info',
    danger = false,
    confirmLabel = 'Continue',
    confirmIcon = '',
    onConfirm,
    onCancel,
  } = $props();
</script>

<div class="overlay top" role="presentation" onclick={(e) => e.target === e.currentTarget && onCancel()}>
  <div class="dialog narrow" role="alertdialog" aria-modal="true">
    <div class="confirm-body">
      <span class="tile {danger ? 'fail' : 'sync'}"><Icon name={icon} size={20} /></span>
      <div class="grow">
        <h2>{title}</h2>
        {#if message}<p>{message}</p>{/if}
        {#if path}<span class="path-pill"><Icon name="folder" size={13} />{path}</span>{/if}
      </div>
    </div>
    <div class="dialog-foot">
      <button type="button" class="btn btn-secondary no-icon" onclick={onCancel}>Cancel</button>
      <button type="button" class="btn {danger ? 'btn-danger' : 'btn-primary'}" class:no-icon={!confirmIcon} onclick={onConfirm}>
        {#if confirmIcon}<Icon name={confirmIcon} size={15} />{/if}
        {confirmLabel}
      </button>
    </div>
  </div>
</div>
