<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import { tr } from '$lib/stores/i18n';
  import { Search, Sun, Moon, Activity, PanelLeftClose, PanelLeftOpen } from 'lucide-svelte';

  let runningCount = $derived(
    appStore.jobs.filter((j) => j.status === 'running' || j.status === 'pending').length
  );
</script>

<header class="topbar">
  <div class="topbar-left">
    <button
      type="button"
      class="icon-btn"
      title={appStore.sidebarCollapsed ? 'Déplier la navigation' : 'Replier la navigation'}
      onclick={() => (appStore.sidebarCollapsed = !appStore.sidebarCollapsed)}
    >
      {#if appStore.sidebarCollapsed}
        <PanelLeftOpen size={17} />
      {:else}
        <PanelLeftClose size={17} />
      {/if}
    </button>

    <div class="brand">
      <span class="brand-mark" aria-hidden="true">R</span>
      <span class="brand-name">RustPDF <span class="brand-sub">Studio</span></span>
    </div>
  </div>

  <button
    type="button"
    class="global-search-trigger"
    onclick={() => (appStore.commandPaletteOpen = true)}
  >
    <Search size={15} />
    <span>{tr(appStore.language, 'searchPlaceholder')}</span>
    <kbd class="shortcut-kbd">Ctrl K</kbd>
  </button>

  <div class="topbar-right">
    <span class="offline-pill" title="Traitement 100 % local et hors ligne">
      <span class="offline-dot"></span>
      {tr(appStore.language, 'localPill')}
    </span>

    <button
      type="button"
      class="icon-btn jobs-btn"
      title="File des tâches"
      onclick={() => (appStore.jobDrawerOpen = !appStore.jobDrawerOpen)}
    >
      <Activity size={17} />
      {#if runningCount > 0}
        <span class="jobs-count tabular-nums">{runningCount}</span>
      {/if}
    </button>

    <button
      type="button"
      class="icon-btn"
      title={appStore.theme === 'dark' ? 'Passer au thème clair' : 'Passer au thème sombre'}
      onclick={() => appStore.toggleTheme()}
    >
      {#if appStore.theme === 'dark'}
        <Sun size={17} />
      {:else}
        <Moon size={17} />
      {/if}
    </button>
  </div>
</header>

<style>
  .topbar {
    height: var(--topbar-height);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 0 14px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .topbar-left,
  .topbar-right {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
  }

  .brand-mark {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: var(--accent);
    color: var(--text-on-accent);
    font-family: var(--font-display);
    font-weight: 800;
    font-size: 14px;
  }

  .brand-name {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 15px;
    letter-spacing: -0.02em;
  }

  .brand-sub {
    font-weight: 500;
    color: var(--text-secondary);
  }

  .global-search-trigger {
    flex: 1;
    max-width: 460px;
    height: 34px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    border: 1px solid var(--border-subtle);
    color: var(--text-muted);
    font-size: 12.5px;
    transition: border-color var(--transition-fast), color var(--transition-fast);
  }

  .global-search-trigger:hover {
    border-color: var(--border-strong);
    color: var(--text-secondary);
  }

  .global-search-trigger span {
    flex: 1;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .shortcut-kbd {
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    color: var(--text-muted);
  }

  .icon-btn {
    position: relative;
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    transition: background var(--transition-fast), color var(--transition-fast);
  }

  .icon-btn:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .offline-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: var(--radius-pill);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .offline-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
  }

  .jobs-count {
    position: absolute;
    top: 3px;
    right: 3px;
    min-width: 15px;
    height: 15px;
    padding: 0 4px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-size: 10px;
    font-weight: 700;
    display: grid;
    place-items: center;
  }

  @media (max-width: 720px) {
    .offline-pill {
      display: none;
    }
  }
</style>
