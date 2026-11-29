<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import { Loader2, XCircle } from 'lucide-svelte';

  let { toolId }: { toolId: string } = $props();

  let activeJob = $derived(
    appStore.jobs.find(
      (j) => j.toolId === toolId && (j.status === 'running' || j.status === 'pending')
    )
  );
</script>

{#if activeJob}
  <div class="job-live panel" role="status" aria-live="polite">
    <div class="job-live-head">
      <div class="job-live-title">
        <Loader2 size={15} class="spin" />
        <span>{activeJob.message || activeJob.operationName}</span>
      </div>
      <div class="job-live-right">
        <span class="job-pct tabular-nums">{activeJob.progress}%</span>
        <button
          type="button"
          class="btn btn-secondary btn-xs"
          onclick={() => appStore.cancelJob(activeJob!.id)}
          title="Interrompre l'opération en cours"
        >
          <XCircle size={13} /> Annuler
        </button>
      </div>
    </div>
    <div class="progress-track">
      <div class="progress-fill" style="width: {Math.max(3, activeJob.progress)}%"></div>
    </div>
  </div>
{/if}

<style>
  .job-live {
    padding: 12px 14px;
    border: 1px solid var(--accent-ring);
    background: var(--bg-elevated);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .job-live-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .job-live-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .job-live-right {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .job-pct {
    font-size: 13px;
    font-weight: 700;
    color: var(--accent);
  }

  .progress-track {
    height: 8px;
    border-radius: 999px;
    background: var(--bg-input);
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    border-radius: 999px;
    background: linear-gradient(90deg, var(--accent), #fb923c);
    transition: width 180ms ease-out;
  }

  :global(.spin) {
    animation: rps-spin 900ms linear infinite;
  }

  @keyframes rps-spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
