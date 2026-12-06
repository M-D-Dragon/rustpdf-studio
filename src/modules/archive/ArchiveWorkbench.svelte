<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import {
    api,
    formatBackendError,
    type ZipArchiveSummary,
    type ZipExtractReport,
  } from '$lib/services/tauri';
  import FilePickerList from '$lib/components/FilePickerList.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import {
    ArrowLeft,
    Play,
    CheckCircle2,
    AlertTriangle,
    FolderOpen,
    HardDrive,
    Zap,
  } from 'lucide-svelte';

  let tool = $derived(appStore.activeToolDescriptor);
  let files = $state<string[]>([]);
  let summary = $state<ZipArchiveSummary | null>(null);
  let report = $state<ZipExtractReport | null>(null);
  let inspecting = $state(false);
  let busy = $state(false);

  // Options
  let lowSsdMode = $state(true);
  let deleteZipAfter = $state(true);
  let createSubfolder = $state(true);

  function fmtBytes(b: number): string {
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} Ko`;
    if (b < 1024 * 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1)} Mo`;
    return `${(b / (1024 * 1024 * 1024)).toFixed(2)} Go`;
  }

  async function onFilesChanged(next: string[]) {
    summary = null;
    report = null;
    if (!next.length) return;
    inspecting = true;
    try {
      summary = await api.zipInspect(next[0]);
    } catch (e) {
      appStore.notify('error', 'Analyse ZIP impossible', formatBackendError(e));
    } finally {
      inspecting = false;
    }
  }

  async function extractZip() {
    if (!files.length || !tool) return;
    const outDir = await open({ directory: true, multiple: false });
    if (typeof outDir !== 'string') return;

    busy = true;
    report = null;
    try {
      const res = await api.zipExtract(files[0], outDir, {
        lowSsdMode,
        deleteZipAfter: deleteZipAfter || lowSsdMode,
        createSubfolder,
      });
      report = res;
      if (res.zipDeleted) {
        files = [];
        summary = null;
      }
      appStore.notify(
        'success',
        'Décompression terminée',
        `${res.filesExtracted} fichier(s) extraits · ${fmtBytes(res.peakSsdSavedBytes)} de pic SSD économisés`
      );
      await appStore.refreshDashboard();
    } catch (e) {
      appStore.notify('error', 'Erreur décompression ZIP', formatBackendError(e));
    } finally {
      busy = false;
    }
  }
</script>

{#if tool}
  <div class="workbench animate-enter">
    <div class="wb-head">
      <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
        <ArrowLeft size={15} /> Retour
      </button>
      <div class="wb-title">
        <span class="wb-ico"><LucideIcon name={tool.icon} size={20} /></span>
        <div>
          <h1>{tool.name}</h1>
          <p>{tool.description}</p>
        </div>
      </div>
      <span class="badge badge-ready">Natif Rust · 0 Mo doublon</span>
    </div>

    <ToolGuideBanner toolId={tool.id} />

    <div class="panel wb-card">
      <FilePickerList
        bind:files
        multiple={false}
        extensions={['zip']}
        label="Glissez ou sélectionnez votre archive .zip (aucune limite de taille)"
        onchanged={onFilesChanged}
      />

      {#if inspecting}
        <div class="ssd-card">Analyse de l'archive ZIP en cours...</div>
      {:else if summary}
        <div class="ssd-card">
          <div class="ssd-head">
            <strong>{summary.fileName}</strong>
            <span class="tabular-nums">
              {summary.fileCount} fichier(s) · Archive {fmtBytes(summary.zipBytes)} → Décompressé {fmtBytes(summary.uncompressedBytes)}
            </span>
          </div>

          <div class="ssd-compare">
            <div class="ssd-box">
              <span class="ssd-lbl">Méthode classique (ZIP + Extrait)</span>
              <strong class="tabular-nums warn-txt">{fmtBytes(summary.estimatedPeakStandardBytes)} requis</strong>
            </div>
            <div class="ssd-box best">
              <span class="ssd-lbl"><Zap size={12} /> Mode Économie SSD (troncature progressive)</span>
              <strong class="tabular-nums ok-txt">
                ~{fmtBytes(summary.estimatedPeakLowSsdBytes)} max (économie {fmtBytes(summary.ssdSavedBytes)})
              </strong>
            </div>
            <div class="ssd-box">
              <span class="ssd-lbl"><HardDrive size={12} /> Espace libre sur votre SSD</span>
              <strong class="tabular-nums">{fmtBytes(summary.availableDiskBytes)}</strong>
            </div>
          </div>

          {#if !summary.fitsStandard && summary.fitsLowSsd}
            <div class="ssd-tip ok">
              L’espace disque disponible est insuffisant pour une extraction standard avec conservation temporaire de l’archive. Le <strong>mode d’extraction progressive économe en stockage SSD</strong> permet d’exécuter l’opération dans la capacité restante.
            </div>
          {:else if !summary.fitsLowSsd}
            <div class="ssd-tip warn">
              <AlertTriangle size={14} /> Attention : même en Mode Économie SSD, l’espace libre semble inférieur à {fmtBytes(summary.estimatedPeakLowSsdBytes)}.
            </div>
          {/if}
        </div>
      {/if}

      <div class="toggles-col">
        <label class="replace-toggle" class:active={lowSsdMode}>
          <input type="checkbox" bind:checked={lowSsdMode} />
          <span>
            <strong>Mode d’extraction progressive économe en stockage SSD (recommandé sur volume restreint)</strong> — extrait séquentiellement les entrées depuis la fin de l’archive vers le début, libère l’espace disque du fichier `.zip` au fil de l’opération par troncature progressive, puis supprime l’archive source à l’issue de la décompression afin de limiter l’empreinte disque maximale aux fichiers extraits.
          </span>
        </label>

        {#if !lowSsdMode}
          <label class="check">
            <input type="checkbox" bind:checked={deleteZipAfter} />
            <span>Supprimer automatiquement le fichier `.zip` une fois l’extraction terminée</span>
          </label>
        {/if}

        <label class="check">
          <input type="checkbox" bind:checked={createSubfolder} />
          <span>Créer un sous-dossier portant le nom de l’archive</span>
        </label>
      </div>

      <ActiveJobProgress toolId={tool.id} />

      <div class="wb-actions">
        <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
          Annuler
        </button>
        <button
          type="button"
          class="btn btn-primary"
          disabled={busy || !files.length}
          onclick={extractZip}
        >
          <Play size={15} />
          {busy ? 'Décompression en cours...' : 'Choisir le dossier & Décompresser'}
        </button>
      </div>

      {#if report}
        <div class="result-banner">
          <CheckCircle2 size={16} />
          <div style="flex:1">
            <strong>{report.filesExtracted} fichier(s) extraits</strong> dans <span class="font-mono">{report.outputDir}</span>
            · Pic SSD réel : <strong>{fmtBytes(report.observedPeakBytes)}</strong> au lieu de {fmtBytes(report.standardPeakBytes)}
            (<strong>-{fmtBytes(report.peakSsdSavedBytes)}</strong> économisés{report.zipDeleted ? ' · ZIP supprimé' : ''}).
          </div>
          <button
            type="button"
            class="btn btn-secondary btn-xs"
            onclick={() => api.revealInExplorer(report!.outputDir)}
          >
            <FolderOpen size={13} /> Ouvrir dossier
          </button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .workbench {
    max-width: 980px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .wb-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    flex-wrap: wrap;
  }
  .wb-title {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1;
  }
  .wb-title h1 { font-size: 20px; }
  .wb-title p { margin: 2px 0 0; font-size: 13px; color: var(--text-secondary); }
  .wb-ico {
    width: 40px; height: 40px; display: grid; place-items: center;
    border-radius: var(--radius-sm); background: var(--accent-soft); color: var(--accent);
  }
  .wb-card { padding: 20px; display: flex; flex-direction: column; gap: 16px; }
  .ssd-card {
    display: flex; flex-direction: column; gap: 10px; padding: 12px 14px;
    border-radius: var(--radius-md); background: var(--bg-elevated);
    border: 1px solid var(--border-subtle); font-size: 12.5px;
  }
  .ssd-head {
    display: flex; justify-content: space-between; gap: 10px; flex-wrap: wrap;
  }
  .ssd-compare {
    display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 10px;
  }
  .ssd-box {
    display: flex; flex-direction: column; gap: 4px; padding: 10px;
    border-radius: var(--radius-sm); background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }
  .ssd-box.best {
    border-color: var(--success);
  }
  .ssd-lbl {
    display: inline-flex; align-items: center; gap: 5px;
    font-size: 11.5px; color: var(--text-muted);
  }
  .ok-txt { color: var(--success); }
  .warn-txt { color: var(--warning); }
  .ssd-tip {
    display: flex; align-items: center; gap: 7px; padding: 8px 10px;
    border-radius: var(--radius-sm); font-size: 12px;
  }
  .ssd-tip.ok { background: var(--success-soft); color: var(--success); }
  .ssd-tip.warn { background: var(--warning-soft); color: var(--warning); }
  .toggles-col { display: flex; flex-direction: column; gap: 8px; }
  .check { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--text-primary); }
  .wb-actions { display: flex; justify-content: flex-end; gap: 10px; }
  .result-banner {
    display: flex; align-items: center; gap: 10px; padding: 12px 14px;
    border-radius: var(--radius-sm); background: var(--success-soft); color: var(--success); font-size: 13px;
  }
</style>
