<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { appStore } from '$lib/stores/app.svelte';
  import { resolveToolViewLoader } from '$lib/app/registry';
  import AppShell from '$lib/layouts/AppShell.svelte';
  import Dashboard from '$lib/modules/home/Dashboard.svelte';
  import ToolsCatalog from '$lib/modules/tools/ToolsCatalog.svelte';
  import SettingsView from '$lib/modules/settings/SettingsView.svelte';
  import SystemView from '$lib/modules/system/SystemView.svelte';
  import HistoryView from '$lib/modules/history/HistoryView.svelte';
  import ProjectsView from '$lib/modules/projects/ProjectsView.svelte';

  onMount(() => {
    void appStore.bootstrap();
  });

  onDestroy(() => {
    appStore.destroy();
  });
</script>

<AppShell>
  {#if appStore.activeToolId}
    {#await resolveToolViewLoader(appStore.activeToolId)()}
      <div class="loading-view">Chargement du module…</div>
    {:then mod}
      {@const ActiveToolComponent = mod.default}
      <ActiveToolComponent />
    {/await}
  {:else if appStore.activeSection === 'home'}
    <Dashboard />
  {:else if appStore.activeSection === 'all-tools'}
    <ToolsCatalog />
  {:else if appStore.activeSection === 'pdf'}
    <ToolsCatalog categoryFilter="pdf" />
  {:else if appStore.activeSection === 'video'}
    <ToolsCatalog categoryFilter="video" />
  {:else if appStore.activeSection === 'audio'}
    <ToolsCatalog categoryFilter="audio" />
  {:else if appStore.activeSection === 'image'}
    <ToolsCatalog categoryFilter="image" />
  {:else if appStore.activeSection === 'office'}
    <ToolsCatalog categoryFilter="office" />
  {:else if appStore.activeSection === 'latex'}
    <ToolsCatalog categoryFilter="latex" />
  {:else if appStore.activeSection === 'batch'}
    <ToolsCatalog categoryFilter="batch" />
  {:else if appStore.activeSection === 'archive'}
    <ToolsCatalog categoryFilter="archive" />
  {:else if appStore.activeSection === 'projects'}
    <ProjectsView />
  {:else if appStore.activeSection === 'history'}
    <HistoryView />
  {:else if appStore.activeSection === 'system'}
    <SystemView />
  {:else if appStore.activeSection === 'settings'}
    <SettingsView />
  {/if}
</AppShell>

<style>
  .loading-view {
    padding: 40px;
    text-align: center;
    color: var(--text-muted);
  }
</style>
