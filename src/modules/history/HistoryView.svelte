<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import { Clock } from 'lucide-svelte';
</script>

<div class="history-page animate-enter">
  <div class="page-head">
    <h1>Historique & Tâches</h1>
    <p class="page-sub">Traitements enregistrés dans la base locale SQLite.</p>
  </div>

  <div class="panel table-wrap">
    {#if appStore.jobs.length === 0}
      <div class="empty-state">
        <Clock size={20} />
        <span>Aucune tâche enregistrée pour l’instant.</span>
      </div>
    {:else}
      <table class="jobs-table">
        <thead>
          <tr>
            <th>Opération</th>
            <th>Module</th>
            <th>État</th>
            <th>Progression</th>
            <th>Démarré</th>
          </tr>
        </thead>
        <tbody>
          {#each appStore.jobs as job}
            <tr>
              <td>{job.operationName}</td>
              <td class="font-mono">{job.toolId}</td>
              <td>{job.status}</td>
              <td class="tabular-nums">{job.progress}%</td>
              <td class="tabular-nums">{job.startedAt.slice(0, 19).replace('T', ' ')}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
</div>

<style>
  .history-page {
    max-width: 1100px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .page-head h1 {
    font-size: 24px;
  }

  .page-sub {
    margin: 4px 0 0;
    color: var(--text-secondary);
  }

  .table-wrap {
    padding: 16px;
    overflow-x: auto;
  }

  .empty-state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 36px;
    color: var(--text-muted);
  }

  .jobs-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  .jobs-table th,
  .jobs-table td {
    text-align: left;
    padding: 10px 12px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .jobs-table th {
    font-size: 11.5px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }
</style>
