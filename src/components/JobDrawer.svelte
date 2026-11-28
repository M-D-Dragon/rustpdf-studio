<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import { X, Ban, CheckCircle2, Clock, AlertCircle } from 'lucide-svelte';

  function statusLabel(s: string) {
    switch (s) {
      case 'pending':
        return 'En attente';
      case 'running':
        return 'En cours';
      case 'completed':
        return 'Terminé';
      case 'cancelled':
        return 'Annulé';
      case 'failed':
        return 'Échec';
      default:
        return s;
    }
  }
</script>

{#if appStore.jobDrawerOpen}
  <aside class="job-drawer" aria-label="File des tâches">
    <div class="drawer-head">
      <div>
        <h3>Tâches & Traitements</h3>
        <p class="drawer-sub">Exécution asynchrone bornée, progression réelle</p>
      </div>
      <button
        type="button"
        class="btn btn-ghost"
        aria-label="Fermer"
        onclick={() => (appStore.jobDrawerOpen = false)}
      >
        <X size={16} />
      </button>
    </div>

    <div class="drawer-body">
      {#if appStore.jobs.length === 0}
        <div class="drawer-empty">
          Aucune tâche enregistrée pour cette session.
        </div>
      {:else}
        {#each appStore.jobs as job (job.id)}
          <div class="job-item">
            <div class="job-top">
              <span class="job-name">{job.operationName}</span>
              <span class="job-state job-state-{job.status}">
                {#if job.status === 'completed'}
                  <CheckCircle2 size={13} />
                {:else if job.status === 'failed'}
                  <AlertCircle size={13} />
                {:else}
                  <Clock size={13} />
                {/if}
                {statusLabel(job.status)}
              </span>
            </div>
            <div class="job-msg">{job.errorMessage ?? job.message}</div>
            {#if job.status === 'running' || job.status === 'pending'}
              <div class="job-progress-row">
                <div class="progress-track">
                  <div class="progress-fill" style="width: {job.progress}%"></div>
                </div>
                <span class="tabular-nums job-pct">{job.progress}%</span>
                <button
                  type="button"
                  class="btn btn-danger btn-xs"
                  onclick={() => appStore.cancelJob(job.id)}
                >
                  <Ban size={12} /> Annuler
                </button>
              </div>
            {/if}
          </div>
        {/each}
      {/if}
    </div>
  </aside>
{/if}

<style>
  .job-drawer {
    position: fixed;
    top: var(--topbar-height);
    right: 0;
    bottom: var(--statusbar-height);
    width: min(390px, 95vw);
    z-index: 50;
    background: var(--bg-surface);
    border-left: 1px solid var(--border-strong);
    box-shadow: var(--shadow-float);
    display: flex;
    flex-direction: column;
  }

  .drawer-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 16px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .drawer-head h3 {
    font-size: 15px;
  }

  .drawer-sub {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--text-muted);
  }

  .drawer-body {
    flex: 1;
    overflow-y: auto;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .drawer-empty {
    padding: 32px 16px;
    text-align: center;
    color: var(--text-muted);
    font-size: 13px;
  }

  .job-item {
    padding: 12px;
    border-radius: var(--radius-md);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .job-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .job-name {
    font-weight: 600;
    font-size: 13px;
  }

  .job-state {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 600;
  }

  .job-state-completed {
    color: var(--success);
  }
  .job-state-failed {
    color: var(--danger);
  }
  .job-state-running {
    color: var(--accent);
  }
  .job-state-cancelled,
  .job-state-pending {
    color: var(--text-muted);
  }

  .job-msg {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .job-progress-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .progress-track {
    flex: 1;
    height: 6px;
    border-radius: 999px;
    background: var(--bg-input);
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    background: var(--accent);
    transition: width 150ms linear;
  }

  .job-pct {
    font-size: 11px;
    color: var(--text-muted);
  }

  .btn-xs {
    min-height: 26px;
    padding: 0 8px;
    font-size: 11px;
  }
</style>
