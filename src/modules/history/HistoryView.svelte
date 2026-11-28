<script lang="ts">
  import { onMount } from 'svelte';
  import { appStore } from '$lib/stores/app.svelte';
  import { api } from '$lib/services/tauri';
  import { Clock, RefreshCw, Copy, Search, FolderOpen } from 'lucide-svelte';

  let tab = $state<'jobs' | 'files'>('jobs');
  let filter = $state('');
  let statusFilter = $state('all');

  onMount(async () => {
    await refresh();
  });

  async function refresh() {
    appStore.jobs = await api.listJobs(100);
    await appStore.refreshDashboard();
  }

  let filteredJobs = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    return appStore.jobs.filter((j) => {
      if (statusFilter !== 'all' && j.status !== statusFilter) return false;
      if (!q) return true;
      return (
        j.operationName.toLowerCase().includes(q) ||
        j.toolId.toLowerCase().includes(q) ||
        (j.outputPath ?? '').toLowerCase().includes(q)
      );
    });
  });

  let recentFiles = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    const list = appStore.dashboard?.recentFiles ?? [];
    if (!q) return list;
    return list.filter(
      (f) => f.fileName.toLowerCase().includes(q) || f.toolId.toLowerCase().includes(q)
    );
  });

  async function copyPath(path: string | null) {
    if (!path) return;
    await navigator.clipboard.writeText(path);
    appStore.notify('info', 'Chemin copié', path);
  }
</script>

<div class="history-page animate-enter">
  <div class="page-head">
    <div>
      <h1>Historique & Tâches</h1>
      <p class="page-sub">Journal des traitements et fichiers récents persistés dans SQLite.</p>
    </div>
    <button type="button" class="btn btn-secondary" onclick={refresh}>
      <RefreshCw size={14} /> Actualiser
    </button>
  </div>

  <div class="toolbar">
    <div class="tabs">
      <button type="button" class:active={tab === 'jobs'} onclick={() => (tab = 'jobs')}>
        Tâches ({appStore.jobs.length})
      </button>
      <button type="button" class:active={tab === 'files'} onclick={() => (tab = 'files')}>
        Fichiers récents ({appStore.dashboard?.recentFiles.length ?? 0})
      </button>
    </div>

    <div class="filters">
      <div class="search-box">
        <Search size={14} />
        <input bind:value={filter} placeholder="Filtrer..." />
      </div>
      {#if tab === 'jobs'}
        <select class="select status-select" bind:value={statusFilter}>
          <option value="all">Tous les états</option>
          <option value="completed">Terminé</option>
          <option value="running">En cours</option>
          <option value="failed">Échec</option>
          <option value="cancelled">Annulé</option>
        </select>
      {/if}
    </div>
  </div>

  <div class="panel table-wrap">
    {#if tab === 'jobs'}
      {#if filteredJobs.length === 0}
        <div class="empty-state">
          <Clock size={20} />
          <span>Aucune tâche correspondante.</span>
        </div>
      {:else}
        <table class="jobs-table">
          <thead>
            <tr>
              <th>Opération</th>
              <th>Module</th>
              <th>État</th>
              <th>Progression</th>
              <th>Sortie</th>
              <th>Démarré</th>
            </tr>
          </thead>
          <tbody>
            {#each filteredJobs as job}
              <tr>
                <td>{job.operationName}</td>
                <td class="font-mono">{job.toolId}</td>
                <td><span class="state-pill state-{job.status}">{job.status}</span></td>
                <td class="tabular-nums">{job.progress}%</td>
                <td>
                  {#if job.outputPath}
                    <div style="display:flex;gap:6px">
                      <button
                        type="button"
                        class="copy-btn font-mono"
                        title={job.outputPath}
                        onclick={() => copyPath(job.outputPath)}
                      >
                        <Copy size={12} /> {job.outputPath.split(/[/\\]/).pop()}
                      </button>
                      <button
                        type="button"
                        class="copy-btn"
                        title="Ouvrir dans l'explorateur"
                        onclick={() => api.revealInExplorer(job.outputPath!)}
                      >
                        <FolderOpen size={12} />
                      </button>
                    </div>
                  {:else}
                    —
                  {/if}
                </td>
                <td class="tabular-nums">{job.startedAt.slice(0, 19).replace('T', ' ')}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {:else if recentFiles.length === 0}
      <div class="empty-state">
        <Clock size={20} />
        <span>Aucun fichier récent enregistré.</span>
      </div>
    {:else}
      <table class="jobs-table">
        <thead>
          <tr>
            <th>Fichier</th>
            <th>Outil</th>
            <th>Taille</th>
            <th>Traité le</th>
            <th>Chemin</th>
          </tr>
        </thead>
        <tbody>
          {#each recentFiles as f}
            <tr>
              <td>{f.fileName}</td>
              <td class="font-mono">{f.toolId}</td>
              <td class="tabular-nums">{(f.fileSize / 1024).toFixed(1)} Ko</td>
              <td class="tabular-nums">{f.processedAt.slice(0, 19).replace('T', ' ')}</td>
              <td>
                <button type="button" class="copy-btn font-mono" onclick={() => copyPath(f.filePath)}>
                  <Copy size={12} /> Copier
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
</div>

<style>
  .history-page { max-width: 1120px; margin: 0 auto; display: flex; flex-direction: column; gap: 16px; }
  .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .page-head h1 { font-size: 24px; }
  .page-sub { margin: 4px 0 0; color: var(--text-secondary); }
  .toolbar { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .tabs { display: flex; gap: 6px; }
  .tabs button { padding: 7px 14px; border-radius: var(--radius-sm); background: var(--bg-card); border: 1px solid var(--border-subtle); font-size: 13px; color: var(--text-secondary); }
  .tabs button.active { background: var(--accent-soft); border-color: var(--accent); color: var(--accent); font-weight: 600; }
  .filters { display: flex; gap: 8px; align-items: center; }
  .search-box { display: flex; align-items: center; gap: 8px; padding: 0 10px; height: 36px; width: 220px; background: var(--bg-input); border: 1px solid var(--border-strong); border-radius: var(--radius-sm); color: var(--text-muted); }
  .search-box input { width: 100%; border: none; background: transparent; outline: none; color: var(--text-primary); }
  .status-select { width: 155px; }
  .table-wrap { padding: 14px; overflow-x: auto; }
  .empty-state { display: flex; align-items: center; justify-content: center; gap: 10px; padding: 36px; color: var(--text-muted); }
  .jobs-table { width: 100%; border-collapse: collapse; font-size: 13px; }
  .jobs-table th, .jobs-table td { text-align: left; padding: 10px 12px; border-bottom: 1px solid var(--border-subtle); }
  .jobs-table th { font-size: 11.5px; text-transform: uppercase; letter-spacing: 0.05em; color: var(--text-muted); }
  .state-pill { padding: 2px 8px; border-radius: 999px; font-size: 11px; font-weight: 600; background: var(--bg-elevated); }
  .state-completed { color: var(--success); background: var(--success-soft); }
  .state-failed { color: var(--danger); background: var(--danger-soft); }
  .state-running { color: var(--accent); background: var(--accent-soft); }
  .copy-btn { display: inline-flex; align-items: center; gap: 6px; padding: 3px 8px; border-radius: 4px; background: var(--bg-elevated); color: var(--text-secondary); font-size: 11.5px; }
  .copy-btn:hover { color: var(--text-primary); }
</style>
