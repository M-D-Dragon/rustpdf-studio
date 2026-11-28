<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import { api, formatBackendError, type AppSettings } from '$lib/services/tauri';
  import { open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import {
    Save,
    RefreshCw,
    Trash2,
    CheckCircle2,
    AlertTriangle,
    HardDrive,
    Cpu,
    FolderOpen,
  } from 'lucide-svelte';

  let draft = $state<AppSettings | null>(null);
  let saving = $state(false);
  let cleaning = $state(false);

  onMount(async () => {
    if (!appStore.settings) {
      appStore.settings = await api.getSettings();
    }
    draft = { ...appStore.settings };
    await appStore.refreshDiagnostics();
  });

  async function save() {
    if (!draft) return;
    saving = true;
    try {
      await appStore.saveSettings(draft);
      draft = { ...appStore.settings! };
    } catch (err) {
      appStore.notify('error', 'Erreur de sauvegarde', formatBackendError(err));
    } finally {
      saving = false;
    }
  }

  async function cleanTemp() {
    cleaning = true;
    try {
      const removed = await api.cleanTempDir();
      await appStore.refreshDiagnostics();
      appStore.notify('success', 'Dossier temporaire nettoyé', `${removed} dossier(s) supprimé(s).`);
    } catch (err) {
      appStore.notify('error', 'Nettoyage impossible', formatBackendError(err));
    } finally {
      cleaning = false;
    }
  }

  async function pickFolder(field: 'outputDir' | 'tempDir') {
    if (!draft) return;
    const chosen = await open({ directory: true, multiple: false });
    if (typeof chosen === 'string') {
      draft = { ...draft, [field]: chosen };
    }
  }

  async function pickBinary(
    field: 'ffmpegPath' | 'libreofficePath' | 'tectonicPath' | 'tesseractPath'
  ) {
    if (!draft) return;
    const chosen = await open({ multiple: false });
    if (typeof chosen === 'string') {
      draft = { ...draft, [field]: chosen };
    }
  }
</script>

<div class="settings-page animate-enter">
  <div class="page-head">
    <div>
      <h1>Paramètres & Diagnostic</h1>
      <p class="page-sub">
        Configuration locale, limites mémoire, moteurs externes et état de la plateforme.
      </p>
    </div>
    <div class="head-actions">
      <button type="button" class="btn btn-secondary" onclick={() => appStore.refreshDiagnostics()}>
        <RefreshCw size={15} /> Actualiser le diagnostic
      </button>
      <button type="button" class="btn btn-primary" disabled={saving || !draft} onclick={save}>
        <Save size={15} /> {saving ? 'Enregistrement...' : 'Enregistrer'}
      </button>
    </div>
  </div>

  {#if draft}
    <div class="settings-grid">
      <!-- General Preferences -->
      <section class="panel card-sec">
        <h2>Apparence & Dossiers</h2>
        <div class="form-grid">
          <label class="field">
            <span>Thème de l’interface</span>
            <select class="select" bind:value={draft.theme}>
              <option value="dark">Sombre (Darkroom)</option>
              <option value="light">Clair (Archival Paper)</option>
            </select>
          </label>

          <label class="field">
            <span>Langue</span>
            <select class="select" bind:value={draft.language}>
              <option value="fr">Français</option>
              <option value="en">English</option>
            </select>
          </label>

          <label class="field span-2">
            <span>Dossier de sortie par défaut</span>
            <div class="input-with-btn">
              <input class="input" type="text" bind:value={draft.outputDir} />
              <button type="button" class="btn btn-secondary" onclick={() => pickFolder('outputDir')}>
                <FolderOpen size={14} /> Parcourir
              </button>
            </div>
          </label>

          <label class="field span-2">
            <span>Dossier temporaire isolé</span>
            <div class="input-with-btn">
              <input class="input" type="text" bind:value={draft.tempDir} />
              <button type="button" class="btn btn-secondary" onclick={() => pickFolder('tempDir')}>
                <FolderOpen size={14} /> Parcourir
              </button>
            </div>
          </label>
        </div>
      </section>

      <!-- Performance & Safety Limits -->
      <section class="panel card-sec">
        <h2>Performance, Sécurité & Sauvegardes</h2>
        <div class="form-grid">
          <label class="field">
            <span>Taille max PDF/Images (Mo, 0 = illimité ; Vidéo/Audio toujours illimités)</span>
            <input class="input tabular-nums" type="number" min="0" max="16384" bind:value={draft.maxFileSizeMb} />
          </label>

          <label class="field">
            <span>Traitements simultanés max</span>
            <input class="input tabular-nums" type="number" min="1" max="8" bind:value={draft.maxConcurrentJobs} />
          </label>

          <label class="field">
            <span>Intervalle auto-sauvegarde (s)</span>
            <input class="input tabular-nums" type="number" min="5" max="300" bind:value={draft.autoSaveIntervalSec} />
          </label>

          <div class="field checks">
            <label class="check-row">
              <input type="checkbox" bind:checked={draft.autoSaveProjects} />
              <span>Sauvegarde automatique des projets</span>
            </label>
            <label class="check-row">
              <input type="checkbox" bind:checked={draft.cleanTempOnExit} />
              <span>Purger les fichiers temporaires au démarrage</span>
            </label>
          </div>
        </div>
      </section>

      <!-- External Engines Paths -->
      <section class="panel card-sec span-full">
        <h2>Chemins personnalisés des moteurs externes (optionnels)</h2>
        <p class="sec-note">
          Laissez vide pour la détection automatique dans le PATH système. Aucun moteur n'est lancé au démarrage.
        </p>
        <div class="form-grid">
          <label class="field">
            <span>FFmpeg</span>
            <div class="input-with-btn">
              <input class="input font-mono" type="text" placeholder="Auto (PATH)" bind:value={draft.ffmpegPath} />
              <button type="button" class="btn btn-secondary" onclick={() => pickBinary('ffmpegPath')}>
                <FolderOpen size={14} />
              </button>
            </div>
          </label>
          <label class="field">
            <span>LibreOffice (soffice)</span>
            <div class="input-with-btn">
              <input class="input font-mono" type="text" placeholder="Auto (PATH)" bind:value={draft.libreofficePath} />
              <button type="button" class="btn btn-secondary" onclick={() => pickBinary('libreofficePath')}>
                <FolderOpen size={14} />
              </button>
            </div>
          </label>
          <label class="field">
            <span>Tectonic (LaTeX)</span>
            <div class="input-with-btn">
              <input class="input font-mono" type="text" placeholder="Auto (PATH)" bind:value={draft.tectonicPath} />
              <button type="button" class="btn btn-secondary" onclick={() => pickBinary('tectonicPath')}>
                <FolderOpen size={14} />
              </button>
            </div>
          </label>
          <label class="field">
            <span>Tesseract OCR</span>
            <div class="input-with-btn">
              <input class="input font-mono" type="text" placeholder="Auto (PATH)" bind:value={draft.tesseractPath} />
              <button type="button" class="btn btn-secondary" onclick={() => pickBinary('tesseractPath')}>
                <FolderOpen size={14} />
              </button>
            </div>
          </label>
        </div>
      </section>
    </div>
  {/if}

  <!-- Real-time System Diagnostics -->
  {#if appStore.diagnostics}
    {@const d = appStore.diagnostics}
    <section class="panel card-sec diag-section">
      <div class="diag-head">
        <div>
          <h2>Diagnostic Système</h2>
          <p class="sec-note">
            RustPDF Studio v{d.appVersion} · {d.osName}/{d.arch} · {d.rustEdition}
          </p>
        </div>
        <button type="button" class="btn btn-secondary" disabled={cleaning} onclick={cleanTemp}>
          <Trash2 size={14} /> {cleaning ? 'Nettoyage...' : 'Nettoyer le dossier temporaire'}
        </button>
      </div>

      <div class="diag-stats">
        <div class="diag-stat">
          <span class="stat-label"><Cpu size={14} /> SQLite</span>
          <span class="stat-val">{d.sqliteOk ? `Opérationnel (${d.sqliteVersion})` : d.sqliteVersion}</span>
        </div>
        <div class="diag-stat">
          <span class="stat-label"><HardDrive size={14} /> Disque disponible</span>
          <span class="stat-val tabular-nums">{d.diskAvailableGb} Go / {d.diskTotalGb} Go</span>
        </div>
        <div class="diag-stat">
          <span class="stat-label">Dossier temporaire</span>
          <span class="stat-val tabular-nums">
            {d.tempDirOk ? 'Accessible' : 'Inaccessible'} ({d.tempFilesCount} entrée(s))
          </span>
        </div>
      </div>

      <h3>Moteurs externes détectés</h3>
      <div class="engines-list">
        {#each d.engines as eng}
          <div class="engine-row">
            <div class="engine-info">
              <div class="engine-title">
                {#if eng.available}
                  <span class="ok-ico"><CheckCircle2 size={15} /></span>
                {:else}
                  <span class="warn-ico"><AlertTriangle size={15} /></span>
                {/if}
                <strong>{eng.name}</strong>
              </div>
              <div class="engine-req">{eng.requiredFor}</div>
              <div class="engine-path font-mono">
                {eng.available ? eng.path : `Installation : ${eng.installHint}`}
              </div>
            </div>
            <span class="badge {eng.available ? 'badge-ready' : 'badge-missing'}">
              {eng.available ? 'Détecté' : 'Absent'}
            </span>
          </div>
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  .settings-page {
    max-width: 1120px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .page-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 14px;
    flex-wrap: wrap;
  }

  .page-head h1 {
    font-size: 24px;
  }

  .page-sub {
    margin: 4px 0 0;
    color: var(--text-secondary);
    font-size: 13.5px;
  }

  .head-actions {
    display: flex;
    gap: 10px;
  }

  .settings-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }

  .card-sec {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .card-sec h2 {
    font-size: 16px;
  }

  .card-sec h3 {
    font-size: 14px;
    margin-top: 6px;
  }

  .sec-note {
    margin: 0;
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .span-full {
    grid-column: 1 / -1;
  }

  .form-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .span-2 {
    grid-column: 1 / -1;
  }

  .input-with-btn {
    display: flex;
    gap: 8px;
  }

  .input-with-btn .input {
    flex: 1;
  }

  .checks {
    justify-content: center;
    gap: 8px;
  }

  .check-row {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-primary);
    font-size: 13px;
  }

  .diag-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .diag-stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
  }

  .diag-stat {
    padding: 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .stat-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .stat-val {
    font-size: 13px;
    font-weight: 600;
  }

  .engines-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .engine-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }

  .engine-title {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 13.5px;
  }

  .ok-ico {
    color: var(--success);
    display: grid;
  }
  .warn-ico {
    color: var(--warning);
    display: grid;
  }

  .engine-req {
    font-size: 12px;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .engine-path {
    font-size: 11.5px;
    color: var(--text-muted);
    margin-top: 4px;
    word-break: break-all;
  }

  @media (max-width: 860px) {
    .settings-grid,
    .form-grid,
    .diag-stats {
      grid-template-columns: 1fr;
    }
  }
</style>
