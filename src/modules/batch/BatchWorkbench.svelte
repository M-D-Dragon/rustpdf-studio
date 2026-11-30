<script lang="ts">
  import { onMount } from 'svelte';
  import { open } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import {
    api,
    formatBackendError,
    type BatchReport,
    type GpuMediaCapabilities,
  } from '$lib/services/tauri';
  import FilePickerList from '$lib/components/FilePickerList.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import { ArrowLeft, Play, CheckCircle2, AlertTriangle, FolderOpen } from 'lucide-svelte';

  let tool = $derived(appStore.activeToolDescriptor);
  let mode = $state<'pdf_compress' | 'image_convert' | 'video_compress' | 'audio_convert'>('video_compress');
  let files = $state<string[]>([]);
  let replaceOriginal = $state(false);
  let busy = $state(false);
  let report = $state<BatchReport | null>(null);
  let gpuCaps = $state<GpuMediaCapabilities | null>(null);

  // Shared options
  let format = $state('mp4');
  let quality = $state(85);
  let maxWidth = $state<number | null>(null);
  let crf = $state(26);
  let codec = $state('h264');
  let hwMode = $state('auto');
  let speedPreset = $state('auto');
  let targetHeight = $state<number | null>(null);
  let bitrateKbps = $state(192);

  onMount(async () => {
    try {
      gpuCaps = await api.mediaGpuInfo();
    } catch {
      gpuCaps = null;
    }
  });

  const modeConfig = {
    video_compress: {
      label: 'Compresser plusieurs vidéos (Rapide GPU/CPU)',
      exts: ['mp4', 'mkv', 'mov', 'webm', 'avi', 'm4v'],
      defaultFmt: 'mp4',
    },
    pdf_compress: {
      label: 'Compresser plusieurs PDF',
      exts: ['pdf'],
      defaultFmt: 'pdf',
    },
    image_convert: {
      label: 'Convertir / Compresser plusieurs images',
      exts: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff'],
      defaultFmt: 'webp',
    },
    audio_convert: {
      label: 'Convertir plusieurs pistes audio',
      exts: ['mp3', 'wav', 'flac', 'aac', 'ogg', 'opus', 'm4a', 'mp4', 'mkv'],
      defaultFmt: 'mp3',
    },
  } as const;

  function onModeChange() {
    files = [];
    report = null;
    format = modeConfig[mode].defaultFmt;
  }

  function fmtBytes(b: number): string {
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} Ko`;
    if (b < 1024 * 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1)} Mo`;
    return `${(b / (1024 * 1024 * 1024)).toFixed(2)} Go`;
  }

  async function runBatch() {
    if (!files.length) {
      appStore.notify('warning', 'Ajoutez au moins un fichier dans la file');
      return;
    }
    let outDir: string | null = null;
    if (!replaceOriginal) {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked !== 'string') return;
      outDir = picked;
    }

    busy = true;
    report = null;
    try {
      const res = await api.batchRun(mode, files, outDir, replaceOriginal, {
        format,
        quality,
        maxWidth: maxWidth || null,
        crf,
        codec: mode === 'video_compress' ? codec : null,
        hwMode: mode === 'video_compress' ? hwMode : null,
        speedPreset,
        targetHeight: mode === 'video_compress' ? targetHeight : null,
        bitrateKbps,
      });
      report = res;
      appStore.notify(
        res.failed === 0 ? 'success' : 'warning',
        `Lot terminé : ${res.succeeded}/${res.totalFiles} réussi(s)`,
        `${fmtBytes(res.totalInputBytes)} → ${fmtBytes(res.totalOutputBytes)}`
      );
      await appStore.refreshDashboard();
    } catch (err) {
      appStore.notify('error', 'Traitement par lots interrompu', formatBackendError(err));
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
      <span class="badge badge-ready">
        {gpuCaps && gpuCaps.detectedGpus.length > 0
          ? `GPU : ${gpuCaps.detectedGpus[0]}`
          : 'File multi-fichiers'}
      </span>
    </div>

    <ToolGuideBanner toolId={tool.id} />

    <div class="panel wb-card">
      <div class="opt-grid">
        <label class="field">
          <span>Opération du lot</span>
          <select class="select" bind:value={mode} onchange={onModeChange}>
            <option value="video_compress">{modeConfig.video_compress.label}</option>
            <option value="pdf_compress">{modeConfig.pdf_compress.label}</option>
            <option value="image_convert">{modeConfig.image_convert.label}</option>
            <option value="audio_convert">{modeConfig.audio_convert.label}</option>
          </select>
        </label>

        {#if mode === 'video_compress'}
          <label class="field">
            <span>Format de sortie</span>
            <select class="select" bind:value={format}>
              <option value="mp4">MP4 (universel)</option>
              <option value="mkv">MKV</option>
              <option value="webm">WebM (VP9)</option>
            </select>
          </label>
          <label class="field">
            <span>Codec & GPU</span>
            <select class="select" bind:value={codec}>
              <option value="h264">H.264 (Universel)</option>
              <option value="hevc">H.265 / HEVC (Compact)</option>
            </select>
          </label>
          <label class="field">
            <span>Accélération GPU</span>
            <select class="select" bind:value={hwMode}>
              <option value="auto">Auto (GPU si dispo)</option>
              <option value="nvenc">NVIDIA NVENC</option>
              <option value="amf">AMD Radeon AMF</option>
              <option value="qsv">Intel QuickSync</option>
              <option value="cpu">CPU multi-cœurs</option>
            </select>
          </label>
          <label class="field">
            <span>Vitesse CPU (repli)</span>
            <select class="select" bind:value={speedPreset}>
              <option value="auto">Veryfast (Rapide)</option>
              <option value="ultrafast">Ultrafast (Max)</option>
              <option value="balanced">Fast (Équilibré)</option>
            </select>
          </label>
          <label class="field">
            <span>Résolution max</span>
            <select class="select" bind:value={targetHeight}>
              <option value={null}>Conserver l’origine</option>
              <option value={1080}>Max 1080p Full HD</option>
              <option value={720}>Max 720p HD</option>
              <option value={480}>Max 480p SD</option>
              <option value={360}>Max 360p Compact</option>
            </select>
          </label>
          <label class="field">
            <span>Compression CRF ({crf})</span>
            <input type="range" min="18" max="36" bind:value={crf} />
          </label>
        {:else if mode === 'image_convert'}
          <label class="field">
            <span>Format cible</span>
            <select class="select" bind:value={format}>
              <option value="webp">WebP</option>
              <option value="jpg">JPEG</option>
              <option value="png">PNG</option>
            </select>
          </label>
          <label class="field">
            <span>Qualité ({quality}%)</span>
            <input type="range" min="20" max="100" bind:value={quality} />
          </label>
          <label class="field">
            <span>Largeur max (px, vide = garder)</span>
            <input class="input tabular-nums" type="number" min="64" bind:value={maxWidth} />
          </label>
        {:else if mode === 'audio_convert'}
          <label class="field">
            <span>Format audio cible</span>
            <select class="select" bind:value={format}>
              <option value="mp3">MP3</option>
              <option value="aac">AAC (m4a)</option>
              <option value="opus">Opus</option>
              <option value="flac">FLAC</option>
              <option value="wav">WAV</option>
            </select>
          </label>
          <label class="field">
            <span>Bitrate (kbps)</span>
            <input class="input tabular-nums" type="number" min="64" max="320" bind:value={bitrateKbps} />
          </label>
        {/if}
      </div>

      <FilePickerList
        bind:files
        multiple={true}
        extensions={[...modeConfig[mode].exts]}
        label="Glissez ou sélectionnez plusieurs fichiers ({modeConfig[mode].exts.join(', ')})"
      />

      {#if files.length > 0}
        <div class="estimate-card">
          <div class="estimate-head">
            <span>Aperçu du lot avant lancement</span>
            <span class="tabular-nums">{files.length} fichier(s) en file d’attente</span>
          </div>
          <div class="estimate-metrics">
            <span>
              Mode : {modeConfig[mode].label} ·
              {replaceOriginal
                ? 'Remplacement direct sécurisé de chaque original'
                : 'Exportation dans un dossier dédié (originaux conservés)'}
            </span>
          </div>
        </div>
      {/if}

      <label class="replace-toggle" class:active={replaceOriginal}>
        <input type="checkbox" bind:checked={replaceOriginal} />
        <span>
          <strong>Remplacer chaque fichier d’origine directement</strong> (après validation de chaque fichier)
        </span>
      </label>

      <ActiveJobProgress toolId={tool.id} />

      <div class="wb-actions">
        <button type="button" class="btn btn-primary" disabled={busy || !files.length} onclick={runBatch}>
          <Play size={15} /> {busy ? 'Traitement du lot en cours...' : `Valider et lancer (${files.length})`}
        </button>
      </div>

      {#if report}
        {@const pctDiff =
          report.totalInputBytes > 0 && report.totalOutputBytes > 0
            ? Math.round(((report.totalOutputBytes - report.totalInputBytes) / report.totalInputBytes) * 100)
            : 0}
        <div class="result-banner" class:warn={pctDiff > 0}>
          {#if pctDiff > 0}
            <AlertTriangle size={16} />
          {:else}
            <CheckCircle2 size={16} />
          {/if}
          <div style="flex:1">
            <strong>{report.succeeded}/{report.totalFiles} fichier(s) traité(s)</strong>
            · {fmtBytes(report.totalInputBytes)} → {fmtBytes(report.totalOutputBytes)}
            {#if pctDiff < 0}(gain total {pctDiff}%){:else if pctDiff > 0}(+{pctDiff}% — plus lourd !){/if}
          </div>
          {#if report.items.find((i) => i.outputPath)?.outputPath}
            <button
              type="button"
              class="btn btn-secondary btn-xs"
              onclick={() => api.revealInExplorer(report!.items.find((i) => i.outputPath)!.outputPath!)}
            >
              <FolderOpen size={13} /> Ouvrir dossier
            </button>
          {/if}
        </div>

        <ul class="batch-items">
          {#each report.items as item}
            <li class="batch-item" class:err={!item.success}>
              <span class="batch-name font-mono">{item.inputPath.split(/[/\\]/).pop()}</span>
              {#if item.success}
                <span class="tabular-nums">{fmtBytes(item.inputBytes)} → {fmtBytes(item.outputBytes)}</span>
              {:else}
                <span class="batch-err"><AlertTriangle size={13} /> {item.error}</span>
              {/if}
            </li>
          {/each}
        </ul>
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
  .opt-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(225px, 1fr));
    gap: 14px;
    align-items: end;
  }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--text-secondary); }
  .wb-actions { display: flex; justify-content: flex-end; }
  .result-banner {
    display: flex; align-items: center; gap: 10px; padding: 12px 14px;
    border-radius: var(--radius-sm); background: var(--success-soft); color: var(--success); font-size: 13px;
  }
  .result-banner.warn {
    background: var(--warning-soft);
    border: 1px solid var(--warning);
    color: var(--warning);
  }
  .batch-items {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .batch-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    font-size: 12px;
  }
  .batch-item.err {
    border: 1px solid var(--danger);
  }
  .batch-err {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--danger);
  }
</style>
