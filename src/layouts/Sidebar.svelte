<script lang="ts">
  import { appStore, type NavSection } from '$lib/stores/app.svelte';
  import { tr, type I18nKey } from '$lib/stores/i18n';
  import {
    Home,
    LayoutGrid,
    FileText,
    Image,
    Clapperboard,
    AudioLines,
    FileSpreadsheet,
    FileCode2,
    Layers,
    FolderArchive,
    FolderKanban,
    History,
    Cpu,
    Settings,
  } from 'lucide-svelte';

  interface NavItem {
    id: NavSection;
    key: I18nKey;
    icon: any;
    group: 'studio' | 'modules' | 'workspace';
  }

  const items: NavItem[] = [
    { id: 'home', key: 'home', icon: Home, group: 'studio' },
    { id: 'all-tools', key: 'allTools', icon: LayoutGrid, group: 'studio' },
    { id: 'pdf', key: 'pdf', icon: FileText, group: 'modules' },
    { id: 'video', key: 'video', icon: Clapperboard, group: 'modules' },
    { id: 'audio', key: 'audio', icon: AudioLines, group: 'modules' },
    { id: 'image', key: 'image', icon: Image, group: 'modules' },
    { id: 'office', key: 'office', icon: FileSpreadsheet, group: 'modules' },
    { id: 'latex', key: 'latex', icon: FileCode2, group: 'modules' },
    { id: 'batch', key: 'batch', icon: Layers, group: 'modules' },
    { id: 'archive', key: 'archive', icon: FolderArchive, group: 'modules' },
    { id: 'projects', key: 'projects', icon: FolderKanban, group: 'workspace' },
    { id: 'history', key: 'history', icon: History, group: 'workspace' },
    { id: 'system', key: 'system', icon: Cpu, group: 'workspace' },
    { id: 'settings', key: 'settings', icon: Settings, group: 'workspace' },
  ];

  const groups: { key: NavItem['group']; labelKey: I18nKey }[] = [
    { key: 'studio', labelKey: 'navStudio' },
    { key: 'modules', labelKey: 'navProcessing' },
    { key: 'workspace', labelKey: 'navWorkspace' },
  ];
</script>

<aside class="sidebar" class:collapsed={appStore.sidebarCollapsed} aria-label="Navigation principale">
  <nav class="nav-scroll">
    {#each groups as group}
      <div class="nav-group">
        {#if !appStore.sidebarCollapsed}
          <div class="nav-group-label">{tr(appStore.language, group.labelKey)}</div>
        {/if}
        {#each items.filter((i) => i.group === group.key) as item}
          {@const Icon = item.icon}
          {@const active = appStore.activeSection === item.id && !appStore.activeToolId}
          {@const label = tr(appStore.language, item.key)}
          <button
            type="button"
            class="nav-item"
            class:active
            title={label}
            onclick={() => appStore.navigate(item.id)}
          >
            <Icon size={17} strokeWidth={active ? 2.1 : 1.75} />
            {#if !appStore.sidebarCollapsed}
              <span>{label}</span>
            {/if}
          </button>
        {/each}
      </div>
    {/each}
  </nav>
</aside>

<style>
  .sidebar {
    width: var(--sidebar-width);
    background: var(--bg-surface);
    border-inline-end: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    transition: width var(--transition-base);
  }

  .sidebar.collapsed {
    width: 62px;
  }

  .nav-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 12px 10px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .nav-group {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .nav-group-label {
    padding: 4px 10px;
    font-size: 10.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: 36px;
    padding: 0 11px;
    border-radius: var(--radius-sm);
    color: var(--text-secondary);
    font-size: 13.5px;
    font-weight: 500;
    transition: background var(--transition-fast), color var(--transition-fast);
  }

  .sidebar.collapsed .nav-item {
    justify-content: center;
    padding: 0;
  }

  .nav-item:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .nav-item.active {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
</style>
