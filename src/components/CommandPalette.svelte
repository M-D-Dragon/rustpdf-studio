<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import LucideIcon from './LucideIcon.svelte';
  import { Search, CornerDownLeft, Settings, FolderKanban, History, Cpu } from 'lucide-svelte';

  let query = $state('');
  let inputEl = $state<HTMLInputElement | null>(null);

  $effect(() => {
    if (appStore.commandPaletteOpen) {
      query = '';
      setTimeout(() => inputEl?.focus(), 10);
    }
  });

  let filteredTools = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return appStore.modules.slice(0, 8);
    return appStore.modules.filter(
      (m) =>
        m.name.toLowerCase().includes(q) ||
        m.description.toLowerCase().includes(q) ||
        m.category.toLowerCase().includes(q) ||
        m.id.toLowerCase().includes(q)
    );
  });

  function close() {
    appStore.commandPaletteOpen = false;
  }

  function pickTool(id: string) {
    close();
    void appStore.openTool(id);
  }

  function pickNav(section: 'projects' | 'history' | 'system' | 'settings') {
    close();
    appStore.navigate(section);
  }
</script>

{#if appStore.commandPaletteOpen}
  <div
    class="palette-backdrop"
    role="dialog"
    aria-modal="true"
    aria-label="Recherche globale"
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) close();
    }}
    onkeydown={(e) => {
      if (e.key === 'Escape') close();
    }}
  >
    <div class="palette-box">
      <div class="palette-input-row">
        <Search size={17} />
        <input
          bind:this={inputEl}
          bind:value={query}
          type="text"
          class="palette-input"
          placeholder="Rechercher un outil, format, moteur ou section..."
        />
        <kbd class="kbd">ESC</kbd>
      </div>

      <div class="palette-results">
        <div class="palette-section-label">Outils & Modules</div>
        {#if filteredTools.length === 0}
          <div class="palette-empty">Aucun outil trouvé pour « {query} ».</div>
        {:else}
          {#each filteredTools as tool}
            <button type="button" class="palette-item" onclick={() => pickTool(tool.id)}>
              <span class="palette-item-icon"><LucideIcon name={tool.icon} size={16} /></span>
              <span class="palette-item-main">
                <span class="palette-item-title">{tool.name}</span>
                <span class="palette-item-sub">{tool.description}</span>
              </span>
              <span class="palette-enter"><CornerDownLeft size={14} /></span>
            </button>
          {/each}
        {/if}

        <div class="palette-section-label">Navigation rapide</div>
        <button type="button" class="palette-item" onclick={() => pickNav('system')}>
          <span class="palette-item-icon"><Cpu size={16} /></span>
          <span class="palette-item-main">
            <span class="palette-item-title">Système & Matériel PC</span>
            <span class="palette-item-sub">Processeur, Carte graphique, RAM, Carte mère, Disques & MSI</span>
          </span>
        </button>
        <button type="button" class="palette-item" onclick={() => pickNav('projects')}>
          <span class="palette-item-icon"><FolderKanban size={16} /></span>
          <span class="palette-item-main">
            <span class="palette-item-title">Mes Projets</span>
            <span class="palette-item-sub">Projets sauvegardés et historique de versions</span>
          </span>
        </button>
        <button type="button" class="palette-item" onclick={() => pickNav('history')}>
          <span class="palette-item-icon"><History size={16} /></span>
          <span class="palette-item-main">
            <span class="palette-item-title">Historique & Tâches</span>
            <span class="palette-item-sub">Journal des traitements et fichiers récents</span>
          </span>
        </button>
        <button type="button" class="palette-item" onclick={() => pickNav('settings')}>
          <span class="palette-item-icon"><Settings size={16} /></span>
          <span class="palette-item-main">
            <span class="palette-item-title">Paramètres & Diagnostic</span>
            <span class="palette-item-sub">Moteurs externes, dossiers, quotas mémoire</span>
          </span>
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .palette-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: var(--bg-overlay);
    backdrop-filter: blur(6px);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 10vh;
  }

  .palette-box {
    width: min(640px, 92vw);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-float);
    overflow: hidden;
    animation: fade-slide-in 150ms var(--ease-out);
  }

  .palette-input-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 16px;
    border-bottom: 1px solid var(--border-subtle);
    color: var(--text-secondary);
  }

  .palette-input {
    flex: 1;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 14.5px;
    outline: none;
  }

  .kbd {
    font-size: 11px;
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--bg-input);
    border: 1px solid var(--border-strong);
    color: var(--text-muted);
  }

  .palette-results {
    max-height: 420px;
    overflow-y: auto;
    padding: 8px;
  }

  .palette-section-label {
    padding: 8px 10px 4px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .palette-item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px;
    border-radius: var(--radius-sm);
    text-align: left;
    transition: background var(--transition-fast);
  }

  .palette-item:hover {
    background: var(--bg-card-hover);
  }

  .palette-item-icon {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    color: var(--accent);
    flex-shrink: 0;
  }

  .palette-item-main {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }

  .palette-item-title {
    font-weight: 600;
    font-size: 13.5px;
    color: var(--text-primary);
  }

  .palette-item-sub {
    font-size: 12px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .palette-enter {
    color: var(--text-muted);
  }

  .palette-empty {
    padding: 20px;
    text-align: center;
    color: var(--text-muted);
  }
</style>
