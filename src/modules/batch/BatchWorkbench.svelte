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
  import SizeDeltaBanner from '$lib/components/SizeDeltaBanner.svelte';
  import PresetChips, { type PresetOption } from '$lib/components/PresetChips.svelte';
  import { ArrowLeft, Play, CheckCircle2, AlertTriangle, FolderOpen } from 'lucide-svelte';

  type BatchMode =
    | 'video_compress'
    | 'video_mute'
    | 'video_enhance'
    | 'video_extract_audio'
    | 'pdf_compress'
    | 'pdf_watermark'
    | 'pdf_protect'
    | 'pdf_export_text'
    | 'image_convert'
    | 'image_resize'
    | 'image_filters'
    | 'image_remove_bg'
    | 'audio_convert'
    | 'office_to_pdf';

  let tool = $derived(appStore.activeToolDescriptor);
  let mode = $state<BatchMode>('video_compress');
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
  let rotateDeg = $state<number>(0);
  let filterName = $state('grayscale');
  let tolerance = $state(28);
  let watermarkText = $state('CONFIDENTIEL');
  let pageNumbers = $state(true);
  let protectPassword = $state('');
  let normalizeAudio = $state(false);
  let activeBatchPreset = $state('balanced');

  const batchVideoPresets: PresetOption[] = [
    { id: 'balanced', label: 'Équilibré GPU', hint: 'H.264 · CRF 26' },
    { id: 'compact_hevc', label: 'Ultra-Compact HEVC', hint: 'H.265 · 720p · CRF 29' },
    { id: 'av1_next', label: 'AV1 (NVENC/SVT)', hint: 'AV1 · CRF 30' },
    { id: 'web_480', label: 'Web 480p Léger', hint: 'H.264 · 480p · CRF 28' },
  ];

  const batchImagePresets: PresetOption[] = [
    { id: 'webp_75', label: 'WebP Ultra-Léger (75%)', hint: 'Compact & net' },
    { id: 'webp_85', label: 'WebP Équilibré (85%)', hint: 'Recommandé' },
    { id: 'jpg_82', label: 'JPEG Universel (82%)', hint: 'Compatibilité max' },
  ];

  function applyBatchVideoPreset(id: string) {
    activeBatchPreset = id;
    format = 'mp4';
    if (id === 'balanced') {
      codec = 'h264';
      crf = 26;
      targetHeight = null;
    } else if (id === 'compact_hevc') {
      codec = 'hevc';
      crf = 29;
      targetHeight = 720;
    } else if (id === 'av1_next') {
      codec = 'av1';
      crf = 30;
      targetHeight = 1080;
    } else if (id === 'web_480') {
      codec = 'h264';
      crf = 28;
      targetHeight = 480;
    }
  }

  function applyBatchImagePreset(id: string) {
    activeBatchPreset = id;
    if (id === 'webp_75') {
      format = 'webp';
      quality = 75;
    } else if (id === 'webp_85') {
      format = 'webp';
      quality = 85;
    } else if (id === 'jpg_82') {
      format = 'jpg';
      quality = 82;
    }
  }

  onMount(async () => {
    try {
      gpuCaps = await api.mediaGpuInfo();
    } catch {
      gpuCaps = null;
    }
  });

  const modeConfig: Record<BatchMode, { label: string; exts: string[]; defaultFmt: string }> = {
    video_compress: {
      label: 'Compresser vidéos (GPU NVENC/AMF + 720p max)',
      exts: ['mp4', 'mkv', 'mov', 'webm', 'avi', 'm4v'],
      defaultFmt: 'mp4',
    },
    video_mute: {
      label: 'Supprimer audio des vidéos (-c:v copy -an)',
      exts: ['mp4', 'mkv', 'mov', 'webm', 'avi', 'm4v'],
      defaultFmt: 'mp4',
    },
    video_enhance: {
      label: 'Améliorer & normaliser vidéos (yadif + R128)',
      exts: ['mp4', 'mkv', 'mov', 'avi', 'm4v'],
      defaultFmt: 'mp4',
    },
    video_extract_audio: {
      label: 'Extraire piste audio MP3 de plusieurs vidéos',
      exts: ['mp4', 'mkv', 'mov', 'webm', 'avi', 'm4v'],
      defaultFmt: 'mp3',
    },
    audio_convert: {
      label: 'Convertir & normaliser pistes audio',
      exts: ['mp3', 'wav', 'flac', 'aac', 'ogg', 'opus', 'm4a', 'mp4', 'mkv'],
      defaultFmt: 'mp3',
    },
    pdf_compress: {
      label: 'Compresser plusieurs PDF (natif Rust)',
      exts: ['pdf'],
      defaultFmt: 'pdf',
    },
    pdf_watermark: {
      label: 'Filigraner / Numéroter plusieurs PDF (natif Rust)',
      exts: ['pdf'],
      defaultFmt: 'pdf',
    },
    pdf_protect: {
      label: 'Chiffrer plusieurs PDF en AES-128 (natif Rust)',
      exts: ['pdf'],
      defaultFmt: 'pdf',
    },
    pdf_export_text: {
      label: 'Exporter texte de plusieurs PDF (TXT/MD/HTML)',
      exts: ['pdf'],
      defaultFmt: 'txt',
    },
    image_convert: {
      label: 'Convertir / Compresser images (natif Rust)',
      exts: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff'],
      defaultFmt: 'webp',
    },
    image_resize: {
      label: 'Redimensionner & Pivoter images (Lanczos3)',
      exts: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff'],
      defaultFmt: 'png',
    },
    image_filters: {
      label: 'Filtres photo en série (N&B, Sépia, Netteté)',
      exts: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff'],
      defaultFmt: 'jpg',
    },
    image_remove_bg: {
      label: 'Détourer le fond en PNG transparent (BFS Rust)',
      exts: ['png', 'jpg', 'jpeg', 'webp', 'bmp'],
      defaultFmt: 'png',
    },
    office_to_pdf: {
      label: 'Office / Markdown / CSV / DOCX → PDF',
      exts: ['md', 'txt', 'csv', 'docx', 'doc', 'odt', 'xlsx', 'xls', 'pptx'],
      defaultFmt: 'pdf',
    },
  };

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
    if (mode === 'pdf_protect' && !protectPassword.trim()) {
      appStore.notify('warning', 'Saisissez un mot de passe pour protéger les PDF');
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
    const isVidEncoded = mode === 'video_compress' || mode === 'video_enhance';
    try {
      const res = await api.batchRun(mode, files, outDir, replaceOriginal, {
        format,
        quality,
        maxWidth: maxWidth || null,
        crf,
        codec: isVidEncoded ? codec : null,
        hwMode: isVidEncoded ? hwMode : null,
        speedPreset,
        targetHeight: isVidEncoded ? targetHeight : null,
        bitrateKbps,
        rotateDeg: mode === 'image_resize' && rotateDeg > 0 ? rotateDeg : null,
        filter: mode === 'image_filters' ? filterName : null,
        tolerance: mode === 'image_remove_bg' ? tolerance : null,
        watermarkText: mode === 'pdf_watermark' ? watermarkText : null,
        pageNumbers: mode === 'pdf_watermark' ? pageNumbers : null,
        password: mode === 'pdf_protect' ? protectPassword : null,
        normalize: mode === 'audio_convert' ? normalizeAudio : null,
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
      {#if mode === 'video_compress' || mode === 'video_enhance'}
        <PresetChips
          title="Modes prédéfinis Vidéo en lot"
          items={batchVideoPresets}
          activeId={activeBatchPreset}
          onselect={applyBatchVideoPreset}
        />
      {:else if mode === 'image_convert' || mode === 'image_resize'}
        <PresetChips
          title="Modes prédéfinis Image en lot"
          items={batchImagePresets}
          activeId={activeBatchPreset}
          onselect={applyBatchImagePreset}
        />
      {/if}

      <div class="opt-grid">
        <label class="field">
          <span>Opération du lot (14 modes)</span>
          <select class="select" bind:value={mode} onchange={onModeChange}>
            <optgroup label="Vidéo (FFmpeg GPU / Copie directe)">
              <option value="video_compress">{modeConfig.video_compress.label}</option>
              <option value="video_mute">{modeConfig.video_mute.label}</option>
              <option value="video_enhance">{modeConfig.video_enhance.label}</option>
              <option value="video_extract_audio">{modeConfig.video_extract_audio.label}</option>
            </optgroup>
            <optgroup label="Audio (FFmpeg)">
              <option value="audio_convert">{modeConfig.audio_convert.label}</option>
            </optgroup>
            <optgroup label="PDF (100% Natif Rust — 0 moteur externe)">
              <option value="pdf_compress">{modeConfig.pdf_compress.label}</option>
              <option value="pdf_watermark">{modeConfig.pdf_watermark.label}</option>
              <option value="pdf_protect">{modeConfig.pdf_protect.label}</option>
              <option value="pdf_export_text">{modeConfig.pdf_export_text.label}</option>
            </optgroup>
            <optgroup label="Images (100% Natif Rust — 0 moteur externe)">
              <option value="image_convert">{modeConfig.image_convert.label}</option>
              <option value="image_resize">{modeConfig.image_resize.label}</option>
              <option value="image_filters">{modeConfig.image_filters.label}</option>
              <option value="image_remove_bg">{modeConfig.image_remove_bg.label}</option>
            </optgroup>
            <optgroup label="Office & Documents (Rust prioritaire)">
              <option value="office_to_pdf">{modeConfig.office_to_pdf.label}</option>
            </optgroup>
          </select>
        </label>

        {#if mode === 'video_compress' || mode === 'video_enhance'}
          <label class="field">
            <span>Format de sortie</span>
            <select class="select" bind:value={format}>
              <option value="mp4">MP4 (universel)</option>
              <option value="mkv">MKV</option>
              <option value="webm">WebM (VP9)</option>
            </select>
          </label>
          <label class="field">
            <span>Codec vidéo</span>
            <select class="select" bind:value={codec}>
              <option value="h264">H.264 / AVC (Universel)</option>
              <option value="hevc">H.265 / HEVC (Compact)</option>
              <option value="av1">AV1 (NVENC/QSV/SVT-AV1)</option>
              <option value="vp9">VP9 (WebM CPU)</option>
            </select>
          </label>
          <label class="field">
            <span>Encodeur GPU / CPU</span>
            <select class="select" bind:value={hwMode}>
              <option value="auto">Auto (GPU si dispo)</option>
              <option value="nvenc">NVIDIA NVENC</option>
              <option value="amf">AMD Radeon AMF</option>
              <option value="qsv">Intel QuickSync</option>
              <option value="videotoolbox">Apple VideoToolbox</option>
              <option value="cpu">CPU multi-cœurs</option>
            </select>
          </label>
          <label class="field">
            <span>Vitesse encodeur</span>
            <select class="select" bind:value={speedPreset}>
              <option value="auto">Auto (Rapide)</option>
              <option value="ultrafast">Ultra-rapide</option>
              <option value="veryfast">Très rapide</option>
              <option value="fast">Qualitatif rapide</option>
              <option value="medium">Qualité standard</option>
              <option value="slow">Compression max (slow)</option>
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
        {:else if mode === 'image_convert' || mode === 'image_resize' || mode === 'image_filters'}
          <label class="field">
            <span>Format cible</span>
            <select class="select" bind:value={format}>
              <option value="webp">WebP</option>
              <option value="jpg">JPEG</option>
              <option value="png">PNG</option>
              <option value="bmp">BMP</option>
              <option value="tiff">TIFF</option>
            </select>
          </label>
          <label class="field">
            <span>Qualité ({quality}%)</span>
            <input type="range" min="20" max="100" bind:value={quality} />
          </label>
          {#if mode === 'image_resize' || mode === 'image_convert'}
            <label class="field">
              <span>Largeur max (px, vide = garder)</span>
              <input class="input tabular-nums" type="number" min="64" bind:value={maxWidth} />
            </label>
          {/if}
          {#if mode === 'image_resize'}
            <label class="field">
              <span>Rotation</span>
              <select class="select" bind:value={rotateDeg}>
                <option value={0}>Aucune (0°)</option>
                <option value={90}>90° horaire</option>
                <option value={180}>180°</option>
                <option value={270}>270°</option>
              </select>
            </label>
          {/if}
          {#if mode === 'image_filters'}
            <label class="field">
              <span>Filtre photo</span>
              <select class="select" bind:value={filterName}>
                <option value="grayscale">Niveaux de gris (N&B)</option>
                <option value="sepia">Sépia</option>
                <option value="invert">Négatif</option>
                <option value="blur">Flou doux</option>
                <option value="sharpen">Netteté renforcée</option>
                <option value="contrast">Contraste +18%</option>
              </select>
            </label>
          {/if}
        {:else if mode === 'image_remove_bg'}
          <label class="field">
            <span>Tolérance fond ({tolerance})</span>
            <input type="range" min="5" max="80" bind:value={tolerance} />
          </label>
        {:else if mode === 'pdf_watermark'}
          <label class="field">
            <span>Texte filigrane</span>
            <input class="input" type="text" placeholder="Ex: CONFIDENTIEL" bind:value={watermarkText} />
          </label>
          <label class="check">
            <input type="checkbox" bind:checked={pageNumbers} />
            <span>Ajouter les numéros de pages</span>
          </label>
        {:else if mode === 'pdf_protect'}
          <label class="field">
            <span>Mot de passe AES-128 commun</span>
            <input class="input" type="password" placeholder="Mot de passe" bind:value={protectPassword} />
          </label>
        {:else if mode === 'pdf_export_text'}
          <label class="field">
            <span>Format d’export</span>
            <select class="select" bind:value={format}>
              <option value="txt">Texte brut (.txt)</option>
              <option value="md">Markdown (.md)</option>
              <option value="html">HTML (.html)</option>
            </select>
          </label>
        {:else if mode === 'audio_convert' || mode === 'video_extract_audio'}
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
          {#if mode === 'audio_convert'}
            <label class="check">
              <input type="checkbox" bind:checked={normalizeAudio} />
              <span>Normalisation EBU R128 (-16 LUFS)</span>
            </label>
          {/if}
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
        {#if report.totalInputBytes > 0 && report.totalOutputBytes > 0}
          <SizeDeltaBanner
            beforeBytes={report.totalInputBytes}
            afterBytes={report.totalOutputBytes}
            label="Bilan total du lot"
            subtitle="{report.succeeded}/{report.totalFiles} fichier(s) traité(s)"
          />
        {/if}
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
