<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import { CheckCircle2, AlertTriangle, Info, XCircle, X } from 'lucide-svelte';
</script>

<div class="toast-stack" aria-live="polite">
  {#each appStore.toasts as toast (toast.id)}
    <div class="toast toast-{toast.kind}">
      <span class="toast-icon">
        {#if toast.kind === 'success'}
          <CheckCircle2 size={17} />
        {:else if toast.kind === 'warning'}
          <AlertTriangle size={17} />
        {:else if toast.kind === 'error'}
          <XCircle size={17} />
        {:else}
          <Info size={17} />
        {/if}
      </span>
      <div class="toast-body">
        <div class="toast-title">{toast.title}</div>
        {#if toast.detail}
          <div class="toast-detail">{toast.detail}</div>
        {/if}
      </div>
      <button
        type="button"
        class="toast-close"
        aria-label="Fermer la notification"
        onclick={() => appStore.dismissToast(toast.id)}
      >
        <X size={14} />
      </button>
    </div>
  {/each}
</div>

<style>
  .toast-stack {
    position: fixed;
    right: 16px;
    bottom: 44px;
    z-index: 70;
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: min(360px, calc(100vw - 32px));
    pointer-events: none;
  }

  .toast {
    pointer-events: auto;
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow-float);
    animation: fade-slide-in 180ms var(--ease-out);
  }

  .toast-success .toast-icon {
    color: var(--success);
  }
  .toast-warning .toast-icon {
    color: var(--warning);
  }
  .toast-error .toast-icon {
    color: var(--danger);
  }
  .toast-info .toast-icon {
    color: var(--info);
  }

  .toast-body {
    flex: 1;
    min-width: 0;
  }

  .toast-title {
    font-weight: 600;
    font-size: 13px;
  }

  .toast-detail {
    font-size: 12px;
    color: var(--text-secondary);
    margin-top: 2px;
    word-break: break-word;
  }

  .toast-close {
    color: var(--text-muted);
    padding: 2px;
    border-radius: 4px;
  }
  .toast-close:hover {
    color: var(--text-primary);
  }
</style>
