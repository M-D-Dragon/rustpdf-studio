<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import {
    api,
    formatBackendError,
    type ProjectDetail,
    type ProjectSummary,
  } from '$lib/services/tauri';
  import {
    Plus,
    Search,
    Save,
    History,
    Paperclip,
    RotateCcw,
    Trash2,
    Download,
    FolderKanban,
  } from 'lucide-svelte';

  let projects = $state<ProjectSummary[]>([]);
  let selected = $state<ProjectDetail | null>(null);
  let search = $state('');
  let newName = $state('');
  let newKind = $state('latex');
  let draftName = $state('');
  let draftContent = $state('');
  let versionNote = $state('');
  let dirty = $state(false);
  let autoTimer: ReturnType<typeof setInterval> | null = null;

  async function loadList() {
    try {
      projects = await api.projectList(search || undefined);
    } catch (err) {
      appStore.notify('error', 'Chargement projets échoué', formatBackendError(err));
    }
  }

  onMount(async () => {
    await loadList();
    const intervalMs = ((appStore.settings?.autoSaveIntervalSec ?? 15) * 1000);
    autoTimer = setInterval(() => {
      if (dirty && selected && appStore.settings?.autoSaveProjects !== false) {
        void saveCurrent(false);
      }
    }, intervalMs);
  });

  onDestroy(() => {
    if (autoTimer) clearInterval(autoTimer);
  });

  async function selectProject(id: string) {
    try {
      const detail = await api.projectGet(id);
      selected = detail;
      draftName = detail.name;
      draftContent = detail.contentText;
      dirty = false;
    } catch (err) {
      appStore.notify('error', 'Ouverture impossible', formatBackendError(err));
    }
  }

  async function createProject() {
    const title = newName.trim() || 'Nouveau projet';
    try {
      const created = await api.projectCreate(title, newKind, '% Contenu du projet\n');
      newName = '';
      await loadList();
      await selectProject(created.id);
      await appStore.refreshDashboard();
      appStore.notify('success', 'Projet créé', created.name);
    } catch (err) {
      appStore.notify('error', 'Création échouée', formatBackendError(err));
    }
  }

  async function saveCurrent(createVersion: boolean) {
    if (!selected) return;
    try {
      const saved = await api.projectSave(
        selected.id,
        draftName,
        draftContent,
        createVersion,
        versionNote || undefined
      );
      selected = saved;
      versionNote = '';
      dirty = false;
      await loadList();
      if (createVersion) {
        appStore.notify('success', 'Instantané enregistré');
      }
    } catch (err) {
      appStore.notify('error', 'Sauvegarde échouée', formatBackendError(err));
    }
  }

  async function restoreVersion(versionId: number) {
    if (!selected) return;
    try {
      const restored = await api.projectRestoreVersion(selected.id, versionId);
      selected = restored;
      draftName = restored.name;
      draftContent = restored.contentText;
      dirty = false;
      appStore.notify('success', 'Version restaurée');
    } catch (err) {
      appStore.notify('error', 'Restauration impossible', formatBackendError(err));
    }
  }

  async function deleteCurrent() {
    if (!selected) return;
    try {
      await api.projectDelete(selected.id);
      selected = null;
      await loadList();
      await appStore.refreshDashboard();
      appStore.notify('info', 'Projet supprimé');
    } catch (err) {
      appStore.notify('error', 'Suppression échouée', formatBackendError(err));
    }
  }

  async function addAsset() {
    if (!selected) return;
    const chosen = await open({ multiple: false });
    if (typeof chosen !== 'string') return;
    try {
      selected = await api.projectAddAsset(selected.id, chosen);
      await loadList();
      appStore.notify('success', 'Pièce jointe ajoutée (stockage SHA-256)');
    } catch (err) {
      appStore.notify('error', 'Ajout impossible', formatBackendError(err));
    }
  }

  async function removeAsset(filename: string) {
    if (!selected) return;
    try {
      selected = await api.projectRemoveAsset(selected.id, filename);
      await loadList();
    } catch (err) {
      appStore.notify('error', 'Suppression impossible', formatBackendError(err));
    }
  }

  async function exportAsset(filename: string) {
    if (!selected) return;
    const dest = await save({ defaultPath: filename });
    if (!dest) return;
    try {
      const out = await api.projectExportAsset(selected.id, filename, dest);
      appStore.notify('success', 'Pièce jointe exportée', out);
    } catch (err) {
      appStore.notify('error', 'Export impossible', formatBackendError(err));
    }
  }
</script>

<div class="projects-layout animate-enter">
  <div class="projects-sidebar panel">
    <div class="ps-head">
      <h2>Mes Projets</h2>
      <div class="search-box">
        <Search size={14} />
        <input bind:value={search} oninput={() => loadList()} placeholder="Rechercher..." />
      </div>
    </div>

    <div class="create-box">
      <input class="input" placeholder="Nom du projet..." bind:value={newName} />
      <div class="create-row">
        <select class="select" bind:value={newKind}>
          <option value="latex">LaTeX</option>
          <option value="document">Document</option>
          <option value="notes">Notes</option>
        </select>
        <button type="button" class="btn btn-primary" onclick={createProject}>
          <Plus size={14} /> Créer
        </button>
      </div>
    </div>

    <div class="ps-list">
      {#each projects as p (p.id)}
        <button
          type="button"
          class="ps-item"
          class:active={selected?.id === p.id}
          onclick={() => selectProject(p.id)}
        >
          <span class="ps-name">{p.name}</span>
          <span class="ps-meta tabular-nums">{p.kind} · v{p.versionCount} · {p.assetCount} PJ</span>
        </button>
      {/each}
    </div>
  </div>

  <div class="projects-main panel">
    {#if !selected}
      <div class="empty-detail">
        <FolderKanban size={28} />
        <p>Sélectionnez ou créez un projet pour éditer son contenu, ses versions et ses pièces jointes.</p>
      </div>
    {:else}
      <div class="detail-head">
        <input
          class="input title-input"
          bind:value={draftName}
          oninput={() => (dirty = true)}
        />
        <div class="detail-actions">
          <span class="save-badge">{dirty ? 'Modifications non enregistrées' : 'Synchronisé'}</span>
          <button type="button" class="btn btn-secondary" onclick={() => saveCurrent(false)}>
            <Save size={14} /> Sauver
          </button>
          <button type="button" class="btn btn-primary" onclick={() => saveCurrent(true)}>
            <History size={14} /> Créer version
          </button>
          <button type="button" class="btn btn-danger" onclick={deleteCurrent}>
            <Trash2 size={14} />
          </button>
        </div>
      </div>

      <div class="note-row">
        <input
          class="input"
          placeholder="Note de version optionnelle (ex: Révision section 2)..."
          bind:value={versionNote}
        />
      </div>

      <textarea
        class="editor-area font-mono"
        bind:value={draftContent}
        oninput={() => (dirty = true)}
      ></textarea>

      <div class="sub-panels">
        <div class="sub-box">
          <div class="sub-head">
            <h3><Paperclip size={14} /> Pièces jointes (stockage dédupliqué)</h3>
            <button type="button" class="btn btn-secondary btn-xs" onclick={addAsset}>
              <Plus size={12} /> Joindre
            </button>
          </div>
          {#if selected.assets.length === 0}
            <p class="muted">Aucune pièce jointe.</p>
          {:else}
            <ul class="sub-list">
              {#each selected.assets as a}
                <li>
                  <span class="font-mono">{a.filename}</span>
                  <div class="sub-actions">
                    <button type="button" class="mini" title="Exporter" onclick={() => exportAsset(a.filename)}>
                      <Download size={13} />
                    </button>
                    <button type="button" class="mini danger" title="Supprimer" onclick={() => removeAsset(a.filename)}>
                      <Trash2 size={13} />
                    </button>
                  </div>
                </li>
              {/each}
            </ul>
          {/if}
        </div>

        <div class="sub-box">
          <div class="sub-head">
            <h3><History size={14} /> Historique des versions</h3>
          </div>
          <ul class="sub-list">
            {#each selected.versions as v}
              <li>
                <div>
                  <strong>v{v.versionNumber}</strong> — {v.note}
                  <div class="muted tabular-nums">{v.createdAt.slice(0, 19).replace('T', ' ')}</div>
                </div>
                <button
                  type="button"
                  class="btn btn-secondary btn-xs"
                  onclick={() => restoreVersion(v.id)}
                >
                  <RotateCcw size={12} /> Restaurer
                </button>
              </li>
            {/each}
          </ul>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .projects-layout {
    max-width: 1260px;
    margin: 0 auto;
    display: grid;
    grid-template-columns: 310px 1fr;
    gap: 16px;
    min-height: 620px;
  }
  .projects-sidebar,
  .projects-main {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .ps-head h2 {
    font-size: 18px;
    margin-bottom: 8px;
  }
  .search-box {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px;
    height: 34px;
    background: var(--bg-input);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
  }
  .search-box input {
    width: 100%;
    border: none;
    background: transparent;
    outline: none;
    color: var(--text-primary);
  }
  .create-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .create-row {
    display: flex;
    gap: 8px;
  }
  .ps-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
  }
  .ps-item {
    display: flex;
    flex-direction: column;
    text-align: left;
    padding: 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }
  .ps-item.active {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .ps-name {
    font-weight: 600;
    font-size: 13px;
  }
  .ps-meta {
    font-size: 11px;
    color: var(--text-muted);
  }
  .empty-detail {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--text-muted);
    text-align: center;
  }
  .detail-head {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .title-input {
    flex: 1;
    font-weight: 600;
    font-size: 15px;
  }
  .detail-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .save-badge {
    font-size: 11.5px;
    color: var(--text-muted);
  }
  .editor-area {
    flex: 1;
    min-height: 240px;
    padding: 14px;
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    border: 1px solid var(--border-strong);
    color: var(--text-primary);
    resize: vertical;
    line-height: 1.55;
  }
  .sub-panels {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .sub-box {
    padding: 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .sub-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .sub-head h3 {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
  }
  .sub-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 160px;
    overflow-y: auto;
    font-size: 12px;
  }
  .sub-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    border-radius: 4px;
    background: var(--bg-card);
  }
  .sub-actions {
    display: flex;
    gap: 4px;
  }
  .mini {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    color: var(--text-secondary);
  }
  .mini:hover {
    color: var(--text-primary);
  }
  .mini.danger:hover {
    color: var(--danger);
  }
  .btn-xs {
    min-height: 26px;
    padding: 0 8px;
    font-size: 11px;
  }
  .muted {
    font-size: 11.5px;
    color: var(--text-muted);
    margin: 0;
  }
  @media (max-width: 900px) {
    .projects-layout,
    .sub-panels {
      grid-template-columns: 1fr;
    }
  }
</style>
