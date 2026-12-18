<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import { tr } from '$lib/stores/i18n';
  import {
    api,
    formatBackendError,
    type AppSettings,
    type EngineAutoDetectReport,
  } from '$lib/services/tauri';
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
    Terminal,
    Download,
    Sparkles,
    ArrowUpCircle,
    ShieldCheck,
  } from 'lucide-svelte';

  let draft = $state<AppSettings | null>(null);
  let saving = $state(false);
  let cleaning = $state(false);
  let detecting = $state(false);
  let checkingUpdates = $state(false);
  let installingAppUpdate = $state(false);
  let checkingEngineUpdates = $state(false);
  let busyEngineId = $state<string | null>(null);
  let detectReport = $state<EngineAutoDetectReport | null>(null);
  let uninstallingApp = $state(false);
  let confirmUninstall = $state(false);

  onMount(async () => {
    if (!appStore.settings) {
      appStore.settings = await api.getSettings();
    }
    draft = {
      updateChannel: 'stable',
      updateRepo: 'MohamedDaboub/rustpdf-studio',
      autoCheckUpdates: true,
      ghostscriptPath: null,
      ...appStore.settings,
    };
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

  async function detectViaTerminal() {
    detecting = true;
    try {
      const rep = await api.autoDetectEngines(true);
      detectReport = rep;
      appStore.settings = rep.settings;
      draft = { ...rep.settings };
      await appStore.refreshDiagnostics();
      appStore.notify(
        rep.foundCount > 0 ? 'success' : 'info',
        'Détection terminal terminée',
        `${rep.foundCount} moteur(s) détecté(s), ${rep.missingCount} absent(s).`
      );
    } catch (err) {
      appStore.notify('error', 'Détection impossible', formatBackendError(err));
    } finally {
      detecting = false;
    }
  }

  async function refreshEngineUpdates() {
    checkingEngineUpdates = true;
    try {
      appStore.diagnostics = await api.getDiagnosticsWithUpdates();
      const updCount = appStore.diagnostics.engines.filter((e) => e.updateAvailable).length;
      appStore.notify(
        updCount > 0 ? 'info' : 'success',
        'Vérification moteurs terminée',
        updCount > 0
          ? `${updCount} mise(s) à jour de moteur disponible(s).`
          : 'Tous les moteurs détectés sont à jour.'
      );
    } catch (err) {
      appStore.notify('error', 'Vérification moteurs impossible', formatBackendError(err));
    } finally {
      checkingEngineUpdates = false;
    }
  }

  async function upgradeAllDetectedEngines() {
    const targets = (appStore.diagnostics?.engines ?? []).filter(
      (e) => e.available && e.installMethod !== 'manual'
    );
    if (targets.length === 0) {
      appStore.notify('info', 'Aucun moteur externe éligible à mettre à jour');
      return;
    }
    for (const eng of targets) {
      await installOrUpgradeEngine(eng.id, true);
    }
  }

  async function installOrUpgradeEngine(engineId: string, upgrade: boolean) {
    busyEngineId = engineId;
    try {
      const res = await api.installExternalEngine(engineId, upgrade);
      appStore.settings = await api.getSettings();
      if (draft && appStore.settings) {
        draft = { ...appStore.settings };
      }
      await appStore.refreshDiagnostics();
      appStore.notify('success', upgrade ? 'Moteur mis à jour' : 'Moteur installé', res.message);
    } catch (err) {
      appStore.notify('error', 'Installation / mise à jour échouée', formatBackendError(err));
    } finally {
      busyEngineId = null;
    }
  }

  async function checkUpdatesNow() {
    if (!draft) return;
    checkingUpdates = true;
    try {
      const info = await appStore.checkUpdates(draft.updateChannel, draft.updateRepo);
      if (info) {
        appStore.notify(
          info.updateAvailable ? 'success' : 'info',
          info.updateAvailable ? 'Mise à jour disponible' : 'Vérification terminée',
          info.statusMessage
        );
      }
    } finally {
      checkingUpdates = false;
    }
  }

  async function launchAppUpdate(
    urlOverride?: string,
    nameOverride?: string,
    shaOverride?: string | null
  ) {
    const info = appStore.updateInfo;
    const url = urlOverride ?? info?.assetUrl;
    const name = nameOverride ?? info?.assetName;
    const sha = shaOverride !== undefined ? shaOverride : info?.assetSha256;
    if (!url || !name) return;
    installingAppUpdate = true;
    try {
      const downloaded = await api.installAppUpdate(url, name, sha ?? null);
      appStore.notify(
        'success',
        'Installateur téléchargé et lancé',
        `Fichier prêt : ${downloaded}`
      );
    } catch (err) {
      appStore.notify('error', 'Échec du téléchargement', formatBackendError(err));
    } finally {
      installingAppUpdate = false;
    }
  }

  async function launchAppUninstall() {
    uninstallingApp = true;
    try {
      const msg = await api.uninstallApp();
      appStore.notify('info', 'Désinstallation lancée', msg);
      confirmUninstall = false;
    } catch (err) {
      appStore.notify('error', 'Désinstallation impossible', formatBackendError(err));
    } finally {
      uninstallingApp = false;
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
    field: 'ffmpegPath' | 'libreofficePath' | 'tectonicPath' | 'tesseractPath' | 'ghostscriptPath'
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
      <h1>{tr(appStore.language, 'settingsTitle')}</h1>
      <p class="page-sub">
        {tr(appStore.language, 'settingsSub')}
      </p>
    </div>
    <div class="head-actions">
      <button type="button" class="btn btn-secondary" onclick={() => appStore.refreshDiagnostics()}>
        <RefreshCw size={15} /> Actualiser le diagnostic
      </button>
      <button type="button" class="btn btn-primary" disabled={saving || !draft} onclick={save}>
        <Save size={15} /> {saving ? tr(appStore.language, 'saving') : tr(appStore.language, 'save')}
      </button>
    </div>
  </div>

  {#if draft}
    <div class="settings-grid">
      <!-- General Preferences -->
      <section class="panel card-sec">
        <h2>{tr(appStore.language, 'appearance')}</h2>
        <div class="form-grid">
          <label class="field">
            <span>Thème de l’interface</span>
            <select class="select" bind:value={draft.theme}>
              <option value="dark">Sombre (Darkroom)</option>
              <option value="light">Clair (Archival Paper)</option>
            </select>
          </label>

          <label class="field">
            <span>Langue / Language / اللغة</span>
            <select
              class="select"
              bind:value={draft.language}
              onchange={() => {
                if (draft) {
                  appStore.applyLanguage(draft.language);
                }
              }}
            >
              <option value="fr">Français</option>
              <option value="en">English</option>
              <option value="ar">العربية (RTL)</option>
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
        <h2>{tr(appStore.language, 'perfTitle')}</h2>
        <div class="form-grid perf-grid">
          <label class="field">
            <span>Taille max PDF/Images (Mo, 0 = illimité)</span>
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
        <p class="sec-note">Les vidéos et l’audio restent toujours sans limite de taille.</p>
      </section>

      <!-- External Engines Paths -->
      <section class="panel card-sec span-full">
        <div class="sec-head-row">
          <div>
            <h2>Chemins personnalisés des moteurs externes (optionnels)</h2>
            <p class="sec-note">
              L’application privilégie au maximum les moteurs natifs Rust intégrés (0 dépendance pour PDF, Images, CSV, Markdown et DOCX). Les moteurs externes ci-dessous ne sont appelés que si nécessaire.
            </p>
          </div>
          <button
            type="button"
            class="btn btn-secondary"
            disabled={detecting}
            onclick={detectViaTerminal}
          >
            <Terminal size={14} />
            {detecting ? 'Scan terminal en cours...' : 'Détection automatique (Terminal)'}
          </button>
        </div>

        <div class="form-grid">
          <label class="field">
            <span>FFmpeg (Vidéo / Audio)</span>
            <div class="input-with-btn">
              <input class="input font-mono" type="text" placeholder="Auto (PATH / Terminal)" bind:value={draft.ffmpegPath} />
              <button type="button" class="btn btn-secondary" onclick={() => pickBinary('ffmpegPath')}>
                <FolderOpen size={14} />
              </button>
            </div>
          </label>
          <label class="field">
            <span>LibreOffice (soffice)</span>
            <div class="input-with-btn">
              <input class="input font-mono" type="text" placeholder="Auto (PATH / Terminal)" bind:value={draft.libreofficePath} />
              <button type="button" class="btn btn-secondary" onclick={() => pickBinary('libreofficePath')}>
                <FolderOpen size={14} />
              </button>
            </div>
          </label>
          <label class="field">
            <span>Tectonic (LaTeX)</span>
            <div class="input-with-btn">
              <input class="input font-mono" type="text" placeholder="Auto (PATH / Terminal)" bind:value={draft.tectonicPath} />
              <button type="button" class="btn btn-secondary" onclick={() => pickBinary('tectonicPath')}>
                <FolderOpen size={14} />
              </button>
            </div>
          </label>
          <label class="field">
            <span>Tesseract OCR</span>
            <div class="input-with-btn">
              <input class="input font-mono" type="text" placeholder="Auto (PATH / Terminal)" bind:value={draft.tesseractPath} />
              <button type="button" class="btn btn-secondary" onclick={() => pickBinary('tesseractPath')}>
                <FolderOpen size={14} />
              </button>
            </div>
          </label>
          <label class="field">
            <span>Ghostscript (PDF/A)</span>
            <div class="input-with-btn">
              <input class="input font-mono" type="text" placeholder="Auto (PATH / Terminal)" bind:value={draft.ghostscriptPath} />
              <button type="button" class="btn btn-secondary" onclick={() => pickBinary('ghostscriptPath')}>
                <FolderOpen size={14} />
              </button>
            </div>
          </label>
        </div>

        {#if detectReport}
          <div class="terminal-report">
            <div class="tr-head">
              <strong>Résultat détection terminal (`where` / `which`) :</strong>
              <span class="tabular-nums">{detectReport.foundCount} trouvé(s) · {detectReport.missingCount} absent(s)</span>
            </div>
            <div class="tr-grid">
              {#each detectReport.items as it}
                <div class="tr-item" class:miss={!it.found}>
                  <span class="tr-name">{it.name}</span>
                  <span class="tr-path font-mono">{it.found ? it.path : it.source}</span>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </section>

      <!-- App Updates -->
      <section class="panel card-sec span-full">
        <div class="sec-head-row">
          <div>
            <h2>Mises à jour de l’application (GitHub Releases)</h2>
            <p class="sec-note">
              Détecte automatiquement les nouvelles versions et correctifs publiés sur GitHub Releases.
            </p>
          </div>
          <button
            type="button"
            class="btn btn-secondary"
            disabled={checkingUpdates}
            onclick={checkUpdatesNow}
          >
            <RefreshCw size={14} />
            {checkingUpdates ? 'Recherche...' : 'Rechercher les mises à jour'}
          </button>
        </div>

        <div class="form-grid">
          <label class="field span-2">
            <span>Dépôt GitHub (propriétaire/dépôt)</span>
            <input class="input font-mono" type="text" placeholder="MohamedDaboub/rustpdf-studio" bind:value={draft.updateRepo} />
          </label>

          <div class="field span-2">
            <label class="check-row">
              <input type="checkbox" bind:checked={draft.autoCheckUpdates} />
              <span>Vérifier automatiquement les mises à jour au lancement de RustPDF Studio</span>
            </label>
          </div>
        </div>

        {#if appStore.updateInfo}
          {@const upd = appStore.updateInfo}
          <div class="update-box" class:available={upd.updateAvailable}>
            <div class="update-top">
              <div class="update-title">
                <Sparkles size={15} />
                <strong>{upd.statusMessage}</strong>
              </div>
              <div class="update-actions" style="display:flex;gap:8px;flex-wrap:wrap;">
                {#if upd.assetUrl && upd.assetName}
                  <button
                    type="button"
                    class="btn {upd.updateAvailable ? 'btn-primary' : 'btn-secondary'} btn-xs"
                    disabled={installingAppUpdate}
                    onclick={() => launchAppUpdate()}
                  >
                    <Download size={13} />
                    {installingAppUpdate
                      ? 'Téléchargement & redémarrage...'
                      : upd.updateAvailable
                        ? `Installer & relancer (${upd.assetName})`
                        : `Réinstaller (${upd.assetName})`}
                  </button>
                {/if}
                {#if upd.altAssetUrl && upd.altAssetName}
                  {@const isZipHotfix = upd.altAssetName.toLowerCase().endsWith('.zip')}
                  <button
                    type="button"
                    class="btn {isZipHotfix && upd.updateAvailable ? 'btn-primary' : 'btn-secondary'} btn-xs"
                    disabled={installingAppUpdate}
                    onclick={() => launchAppUpdate(upd.altAssetUrl!, upd.altAssetName!, upd.altAssetSha256)}
                  >
                    <Download size={13} />
                    {isZipHotfix
                      ? `⚡ Patch Hotfix Rapide (${(upd.altAssetSizeBytes / (1024 * 1024)).toFixed(1)} Mo)`
                      : upd.altAssetName}
                  </button>
                {/if}
                {#if upd.installInfo?.canUninstall && !confirmUninstall}
                  <button
                    type="button"
                    class="btn btn-secondary btn-xs"
                    onclick={() => (confirmUninstall = true)}
                  >
                    <Trash2 size={13} /> Désinstaller ({upd.installInfo.installKind.toUpperCase()})
                  </button>
                {/if}
              </div>
            </div>
            {#if confirmUninstall}
              <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;padding-top:6px;">
                <span class="sec-note">Lancer la désinstallation Windows ({upd.installInfo.installKind.toUpperCase()}) ?</span>
                <div style="display:flex;gap:6px;">
                  <button type="button" class="btn btn-secondary btn-xs" onclick={() => (confirmUninstall = false)}>Annuler</button>
                  <button type="button" class="btn btn-primary btn-xs" disabled={uninstallingApp} onclick={launchAppUninstall}>
                    <Trash2 size={13} /> {uninstallingApp ? 'Ouverture...' : 'Confirmer désinstallation'}
                  </button>
                </div>
              </div>
            {/if}
            {#if upd.releaseNotes}
              <p class="update-notes">{upd.releaseNotes.slice(0, 280)}{upd.releaseNotes.length > 280 ? '…' : ''}</p>
            {/if}
          </div>
        {/if}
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
        <div class="diag-actions">
          <button
            type="button"
            class="btn btn-secondary"
            disabled={checkingEngineUpdates}
            onclick={refreshEngineUpdates}
          >
            <ArrowUpCircle size={14} />
            {checkingEngineUpdates ? 'Scan mises à jour...' : 'Vérifier mises à jour moteurs'}
          </button>
          <button
            type="button"
            class="btn btn-primary"
            disabled={busyEngineId !== null}
            onclick={upgradeAllDetectedEngines}
          >
            <RefreshCw size={14} />
            {busyEngineId ? 'Mise à jour...' : 'Tout mettre à jour'}
          </button>
          <button type="button" class="btn btn-secondary" disabled={cleaning} onclick={cleanTemp}>
            <Trash2 size={14} /> {cleaning ? 'Nettoyage...' : 'Nettoyer le dossier temporaire'}
          </button>
        </div>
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

      <div class="native-box">
        <div class="native-head">
          <ShieldCheck size={15} />
          <strong>Moteurs natifs Rust intégrés (0 moteur externe requis)</strong>
        </div>
        <ul class="native-list">
          {#each d.builtinLibraries as lib}
            <li>{lib}</li>
          {/each}
        </ul>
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
                {#if eng.isOptional}
                  <span class="badge badge-planned">Optionnel (Rust natif OK)</span>
                {/if}
                {#if eng.updateAvailable}
                  <span class="badge badge-missing">MàJ dispo : {eng.updateAvailable}</span>
                {/if}
              </div>
              <div class="engine-req">{eng.requiredFor}</div>
              <div class="engine-path font-mono">
                {#if eng.available}
                  {eng.path}{eng.version ? ` · ${eng.version}` : ''}
                {:else}
                  Installation : {eng.installHint}
                {/if}
              </div>
            </div>
            <div class="engine-btns">
              {#if !eng.available && eng.installMethod !== 'manual'}
                <button
                  type="button"
                  class="btn btn-primary btn-xs"
                  disabled={busyEngineId !== null}
                  onclick={() => installOrUpgradeEngine(eng.id, false)}
                >
                  <Download size={13} />
                  {busyEngineId === eng.id ? 'Installation système...' : 'Installer sur le PC'}
                </button>
              {:else if eng.available && eng.installMethod !== 'manual'}
                <button
                  type="button"
                  class="btn btn-secondary btn-xs"
                  disabled={busyEngineId !== null}
                  onclick={() => installOrUpgradeEngine(eng.id, true)}
                  title="Installe ou remplace la version système active (Winget / Scoop) et rafraîchit le PATH"
                >
                  <ArrowUpCircle size={13} />
                  {busyEngineId === eng.id
                    ? 'Mise à jour système...'
                    : eng.updateAvailable
                      ? `Mettre à jour (${eng.updateAvailable})`
                      : 'Mettre à niveau / Réinstaller'}
                </button>
              {/if}
              <span class="badge {eng.available ? 'badge-ready' : 'badge-missing'}">
                {eng.available ? 'Détecté' : 'Absent'}
              </span>
            </div>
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
    gap: 14px 16px;
    align-items: end;
  }

  .perf-grid .checks {
    align-self: stretch;
    justify-content: center;
    gap: 10px;
    padding-bottom: 2px;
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

  .sec-head-row,
  .diag-actions,
  .engine-btns,
  .update-top,
  .tr-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .terminal-report,
  .update-box,
  .native-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 12.5px;
  }

  .update-box.available {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .update-title,
  .native-head {
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .native-head :global(svg) {
    color: var(--success);
  }

  .native-list {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .update-notes {
    margin: 0;
    font-size: 12px;
    color: var(--text-secondary);
    white-space: pre-line;
  }

  .tr-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }

  .tr-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }

  .tr-item.miss .tr-path {
    color: var(--warning);
  }

  .tr-name {
    font-weight: 600;
    font-size: 12px;
  }

  .tr-path {
    font-size: 11px;
    color: var(--text-muted);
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
