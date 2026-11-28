<script lang="ts">
  import { appStore, type NavSection } from '$lib/stores/app.svelte';
  import {
    Home,
    LayoutGrid,
    FileText,
    Image,
    Film,
    FileSpreadsheet,
    FileCode2,
    FolderKanban,
    History,
    Settings,
  } from 'lucide-svelte';

  interface NavItem {
    id: NavSection;
    label: string;
    icon: any;
    group: 'studio' | 'modules' | 'workspace';
  }

  const items: NavItem[] = [
    { id: 'home', label: 'Accueil', icon: Home, group: 'studio' },
    { id: 'all-tools', label: 'Tous les outils', icon: LayoutGrid, group: 'studio' },
    { id: 'pdf', label: 'PDF', icon: FileText, group: 'modules' },
    { id: 'image', label: 'Images', icon: Image, group: 'modules' },
    { id: 'media', label: 'Audio et vidéo', icon: Film, group: 'modules' },
    { id: 'office', label: 'Office', icon: FileSpreadsheet, group: 'modules' },
    { id: 'latex', label: 'LaTeX', icon: FileCode2, group: 'modules' },
    { id: 'projects', label: 'Mes projets', icon: FolderKanban, group: 'workspace' },
    { id: 'history', label: 'Historique', icon: History, group: 'workspace' },
    { id: 'settings', label: 'Paramètres', icon: Settings, group: 'workspace' },
  ];

  const groups: { key: NavItem['group']; title: string }[] = [
    { key: 'studio', title: 'Studio' },
    { key: 'modules', title: 'Traitement' },
    { key: 'workspace', title: 'Espace' },
  ];
</script>

<aside class="sidebar" class:collapsed={appStore.sidebarCollapsed} aria-label="Navigation principale">
  <nav class="nav-scroll">
    {#each groups as group}
      <div class="nav-group">
        {#if !appStore.sidebarCollapsed}
          <div class="nav-group-label">{group.title}</div>
        {/if}
        {#each items.filter((i) => i.group === group.key) as item}
          {@const Icon = item.icon}
          {@const active = appStore.activeSection === item.id && !appStore.activeToolId}
          <button
            type="button"
            class="nav-item"
            class:active
            title={item.label}
            onclick={() => appStore.navigate(item.id)}
          >
            <Icon size={17} strokeWidth={active ? 2.1 : 1.75} />
            {#if !appStore.sidebarCollapsed}
              <span>{item.label}</span>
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
    border-right: 1px solid var(--border-subtle);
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
