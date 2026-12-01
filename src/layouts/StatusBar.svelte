<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import { tr } from '$lib/stores/i18n';
  import { Database, Cpu, Activity, Sparkles } from 'lucide-svelte';

  let activeJob = $derived(
    appStore.jobs.find((j) => j.status === 'running' || j.status === 'pending')
  );
  let loadedCount = $derived(appStore.modules.filter((m) => m.loaded).length);
</script>

<footer class="statusbar">
  <div class="status-left">
    <span class="status-chip">
      <Database size={12} />
      {tr(appStore.language, 'sqliteLocal')}
    </span>
    <span class="status-chip tabular-nums">
      <Cpu size={12} />
      {loadedCount} module{loadedCount > 1 ? 's' : ''} actif{loadedCount > 1 ? 's' : ''}
    </span>
    {#if appStore.updateInfo?.updateAvailable}
      <button
        type="button"
        class="status-update"
        onclick={() => appStore.navigate('settings')}
        title={appStore.updateInfo.statusMessage}
      >
        <Sparkles size={11} />
        Mise à jour {appStore.updateInfo.latestTag}
      </button>
    {/if}
  </div>

  <button
    type="button"
    class="status-right"
    onclick={() => (appStore.jobDrawerOpen = !appStore.jobDrawerOpen)}
  >
    {#if activeJob}
      <Activity size={12} />
      <span>{activeJob.operationName} — {activeJob.progress}%</span>
    {:else}
      <Activity size={12} />
      <span>{tr(appStore.language, 'readyIdle')}</span>
    {/if}
  </button>
</footer>

<style>
  .statusbar {
    height: var(--statusbar-height);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 14px;
    background: var(--bg-surface);
    border-top: 1px solid var(--border-subtle);
    font-size: 11.5px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .status-left {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .status-chip,
  .status-right {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .status-right {
    color: var(--text-secondary);
    padding: 2px 8px;
    border-radius: 4px;
  }

  .status-right:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .status-update {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
    font-size: 11px;
  }

  .status-update:hover {
    filter: brightness(1.1);
  }
</style>
