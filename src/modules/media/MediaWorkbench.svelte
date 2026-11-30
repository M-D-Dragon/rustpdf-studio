<script lang="ts">
  import { onMount } from 'svelte';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import {
    api,
    formatBackendError,
    type GpuMediaCapabilities,
    type MediaInfo,
    type VideoBatchReport,
    type VideoBatchTask,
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
    Info,
    FolderOpen,
    CopyCheck,
    Cpu,
  } from 'lucide-svelte';

  interface PerVideoConfig {
    operation: string;
    outputFormat: string;
    crf: number;
    codec: string;
    hwMode: string;
    speedPreset: string;
    fastTrim: boolean;
    compressHeight: number | null;
    targetHeight: number;
    fps: number;
    startSec: number;
    durationSec: number;
    replaceOriginal: boolean;
  }

  let tool = $derived(appStore.activeToolDescriptor);
  let files = $state<string[]>([]);
  let busy = $state(false);
  let resultText = $state<string | null>(null);
  let lastOutputPath = $state<string | null>(null);
  let mediaInfo = $state<MediaInfo | null>(null);
  let mediaInfoMap = $state<Record<string, MediaInfo>>({});
  let gpuCaps = $state<GpuMediaCapabilities | null>(null);
  let replaceOriginal = $state(false);

  // Audio opts
  let audioOp = $state('convert');
  let audioFormat = $state('mp3');
  let bitrate = $state(192);
  let startSec = $state(0);
  let durationSec = $state(0);
  let volumeFactor = $state(1.0);
  let speedFactor = $state(1.0);
  let reverseAudio = $state(false);

  // Video opts
  let videoOp = $state('compress');
  let videoFormat = $state('mp4');
  let crf = $state(26);
  let codec = $state('h264');
  let hwMode = $state('auto');
  let speedPreset = $state('auto');
  let fastTrim = $state(true);
  let compressHeight = $state<number | null>(null);
  let targetHeight = $state(720);
  let fps = $state(12);

  // Multi-video parallel controls
  let parallelism = $state(2);
  let autoSyncAll = $state(true);
  let showPerVideo = $state(false);
  let perVideoConfig = $state<Record<string, PerVideoConfig>>({});
  let batchReport = $state<VideoBatchReport | null>(null);

  let isAudioTool = $derived(
    tool ? tool.id.startsWith('audio.') || tool.id === 'media.audio' : false
  );
  let isLegacyMedia = $derived(
    tool?.id === 'media.audio' || tool?.id === 'media.video'
  );

  let effectiveVideoOp = $derived.by(() => {
    switch (tool?.id) {
      case 'video.compress':
        return 'compress';
      case 'video.convert':
        return 'convert';
      case 'video.trim':
        return 'trim';
      case 'video.resize':
        return 'resize';
      case 'video.gif':
        return 'gif';
      case 'video.frames':
        return 'frames';
      case 'video.extract_audio':
        return 'extract_audio';
      default:
        return videoOp;
    }
  });

  let effectiveAudioOp = $derived.by(() => {
    switch (tool?.id) {
      case 'audio.convert':
        return 'convert';
      case 'audio.trim':
        return 'trim';
      case 'audio.effects':
        return 'effects';
      case 'audio.merge':
        return 'merge';
      default:
        return audioOp;
    }
  });

  onMount(async () => {
    try {
      gpuCaps = await api.mediaGpuInfo();
    } catch {
      gpuCaps = null;
    }
  });

  // Reset per-tool transient outputs cleanly when switching separated cards
  $effect(() => {
    void tool?.id;
    files = [];
    resultText = null;
    lastOutputPath = null;
    mediaInfo = null;
    mediaInfoMap = {};
    perVideoConfig = {};
    batchReport = null;
  });

  function fmtBytes(b: number): string {
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} Ko`;
    if (b < 1024 * 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1)} Mo`;
    return `${(b / (1024 * 1024 * 1024)).toFixed(2)} Go`;
  }

  function snapshotGlobalVideoConfig(): PerVideoConfig {
    return {
      operation: effectiveVideoOp,
      outputFormat: videoFormat,
      crf,
      codec,
      hwMode,
      speedPreset,
      fastTrim,
      compressHeight,
      targetHeight,
      fps,
      startSec,
      durationSec,
      replaceOriginal,
    };
  }

  function applyGlobalToAllVideos() {
    const tpl = snapshotGlobalVideoConfig();
    const next: Record<string, PerVideoConfig> = {};
    for (const f of files) {
      next[f] = { ...tpl };
    }
    perVideoConfig = next;
  }

  $effect(() => {
    const tpl: PerVideoConfig = {
      operation: effectiveVideoOp,
      outputFormat: videoFormat,
      crf,
      codec,
      hwMode,
      speedPreset,
      fastTrim,
      compressHeight,
      targetHeight,
      fps,
      startSec,
      durationSec,
      replaceOriginal,
    };
    const currentFiles = [...files];
    if (isAudioTool || !autoSyncAll || currentFiles.length === 0) return;
    const next: Record<string, PerVideoConfig> = {};
    for (const f of currentFiles) {
      next[f] = { ...tpl };
    }
    perVideoConfig = next;
  });

  let canReplaceInPlace = $derived(
    isAudioTool ? effectiveAudioOp !== 'merge' : effectiveVideoOp !== 'frames'
  );

  let primaryCtaLabel = $derived.by(() => {
    if (busy) return 'Traitement FFmpeg en cours...';
    if (!isAudioTool && files.length > 1) {
      return `Lancer (${files.length} vidéos · ×${parallelism})`;
    }
    switch (tool?.id) {
      case 'audio.convert':
      case 'video.convert':
        return 'Convertir';
      case 'audio.trim':
      case 'video.trim':
        return 'Découper';
      case 'audio.effects':
        return 'Appliquer effets';
      case 'audio.merge':
        return 'Fusionner';
      case 'video.compress':
        return 'Compresser';
      case 'video.resize':
        return 'Redimensionner';
      case 'video.gif':
        return 'Créer GIF';
      case 'video.frames':
        return 'Extraire Frames';
      case 'video.extract_audio':
        return 'Extraire Audio';
      default:
        return 'Valider et exécuter';
    }
  });

  function estimateForSingleVideo(info: MediaInfo, cfg: PerVideoConfig) {
    const totalDur = info.durationSec || 0;
    const effDur =
      cfg.durationSec > 0
        ? Math.min(cfg.durationSec, Math.max(0, totalDur - cfg.startSec))
        : Math.max(0, totalDur - cfg.startSec);
    const ratioDur = totalDur > 0 ? effDur / totalDur : 1;
    const baseBytes = info.fileSize * ratioDur;
    const vStream = info.streams.find((s) => s.codecType === 'video');
    const srcW = vStream?.width ?? 1920;
    const srcH = vStream?.height ?? 1080;

    if (cfg.operation === 'frames') {
      const count = Math.max(1, Math.ceil(effDur * cfg.fps));
      return {
        summary: `~${count} images PNG (${srcW}×${srcH} px à ${cfg.fps} FPS)`,
        minBytes: count * 120_000,
        maxBytes: count * 650_000,
      };
    }
    if (cfg.operation === 'extract_audio') {
      const est = (effDur * 192 * 1000) / 8;
      return {
        summary: `Piste audio MP3 (${effDur.toFixed(1)}s, 192 kbps)`,
        minBytes: est * 0.85,
        maxBytes: est * 1.15,
      };
    }
    if (cfg.operation === 'gif') {
      const estW = Math.round((srcW * cfg.targetHeight) / Math.max(1, srcH));
      const frames = Math.max(1, Math.ceil(effDur * cfg.fps));
      const est = frames * estW * cfg.targetHeight * 0.16;
      return {
        summary: `GIF ${estW}×${cfg.targetHeight} px · ${cfg.fps} FPS (~${frames} frames)`,
        minBytes: est * 0.55,
        maxBytes: est * 1.45,
      };
    }
    if (cfg.operation === 'compress') {
      const factor = Math.pow(0.84, cfg.crf - 18) * (cfg.codec === 'hevc' ? 0.72 : 1.0);
      const scaleArea =
        cfg.compressHeight && srcH > 0
          ? Math.min(1, (cfg.compressHeight * cfg.compressHeight) / (srcH * srcH))
          : 1;
      const est = Math.max(baseBytes * 0.05, baseBytes * factor * scaleArea);
      const resLabel = cfg.compressHeight
        ? `${Math.round((srcW * cfg.compressHeight) / Math.max(1, srcH))}×${cfg.compressHeight} px`
        : `${srcW}×${srcH} px`;
      return {
        summary: `${cfg.codec.toUpperCase()} CRF ${cfg.crf} · ${resLabel} · ${effDur.toFixed(1)}s`,
        minBytes: est * 0.6,
        maxBytes: Math.min(baseBytes, est * 1.45),
      };
    }
    if (cfg.operation === 'resize') {
      const estW = Math.round((srcW * cfg.targetHeight) / Math.max(1, srcH));
      const scaleArea = (cfg.targetHeight * cfg.targetHeight) / Math.max(1, srcH * srcH);
      const est = baseBytes * Math.min(1, Math.max(0.18, scaleArea));
      return {
        summary: `Résolution ${estW}×${cfg.targetHeight} px (${cfg.codec.toUpperCase()}) · ${effDur.toFixed(1)}s`,
        minBytes: est * 0.65,
        maxBytes: est * 1.35,
      };
    }
    if (cfg.operation === 'trim') {
      return {
        summary: `${cfg.fastTrim ? 'Coupe instantanée sans perte' : 'Découpe ré-encodée'} · ${effDur.toFixed(1)}s`,
        minBytes: baseBytes * 0.9,
        maxBytes: baseBytes * 1.08,
      };
    }
    return {
      summary: `${cfg.outputFormat.toUpperCase()} · ${srcW}×${srcH} px · ${effDur.toFixed(1)}s`,
      minBytes: baseBytes * 0.75,
      maxBytes: baseBytes * 1.15,
    };
  }

  let estimate = $derived.by(() => {
    if (!tool || files.length === 0) return null;

    if (isAudioTool) {
      if (!mediaInfo) return null;
      const totalDur = mediaInfo.durationSec || 0;
      const rawEff =
        durationSec > 0
          ? Math.min(durationSec, Math.max(0, totalDur - startSec))
          : Math.max(0, totalDur - startSec);
      const effDur = effectiveAudioOp === 'effects' && speedFactor > 0 ? rawEff / speedFactor : rawEff;
      const est =
        audioFormat === 'wav' ? effDur * 44100 * 2 * 2 : (effDur * bitrate * 1000) / 8;
      return {
        inputBytes: mediaInfo.fileSize,
        summary: `${effDur.toFixed(1)}s · ${audioFormat.toUpperCase()} à ${bitrate} kbps`,
        minBytes: est * 0.85,
        maxBytes: est * 1.15,
      };
    }

    if (files.length === 1) {
      const info = mediaInfoMap[files[0]] ?? mediaInfo;
      if (!info) return null;
      const cfg = perVideoConfig[files[0]] ?? snapshotGlobalVideoConfig();
      const single = estimateForSingleVideo(info, cfg);
      return {
        inputBytes: info.fileSize,
        ...single,
      };
    }

    let totalIn = 0;
    let minSum = 0;
    let maxSum = 0;
    let probedCount = 0;
    let totalDur = 0;
    for (const f of files) {
      const info = mediaInfoMap[f];
      if (!info) continue;
      probedCount += 1;
      totalIn += info.fileSize;
      totalDur += info.durationSec || 0;
      const cfg = perVideoConfig[f] ?? snapshotGlobalVideoConfig();
      const s = estimateForSingleVideo(info, cfg);
      minSum += s.minBytes;
      maxSum += s.maxBytes;
    }
    if (probedCount === 0) return null;
    return {
      inputBytes: totalIn,
      summary: `${probedCount} vidéo(s) · durée totale ${totalDur.toFixed(0)}s · ×${parallelism} en parallèle`,
      minBytes: minSum,
      maxBytes: maxSum,
    };
  });

  async function onFilesChanged(next: string[]) {
    resultText = null;
    lastOutputPath = null;
    batchReport = null;
    if (!next.length) {
      mediaInfo = null;
      mediaInfoMap = {};
      perVideoConfig = {};
      return;
    }

    const tpl = snapshotGlobalVideoConfig();
    const nextCfg: Record<string, PerVideoConfig> = {};
    for (const p of next) {
      nextCfg[p] = perVideoConfig[p] ? { ...perVideoConfig[p] } : { ...tpl };
    }
    perVideoConfig = nextCfg;

    const toProbe = next.filter((p) => !mediaInfoMap[p]);
    if (toProbe.length > 0) {
      const probedEntries = await Promise.allSettled(
        toProbe.map(async (p) => [p, await api.mediaProbe(p)] as const)
      );
      const updated = { ...mediaInfoMap };
      for (const r of probedEntries) {
        if (r.status === 'fulfilled') {
          updated[r.value[0]] = r.value[1];
        }
      }
      mediaInfoMap = updated;
    }
    mediaInfo = mediaInfoMap[next[0]] ?? null;
  }

  async function run() {
    if (!tool || files.length === 0) {
      appStore.notify('warning', 'Sélectionnez un fichier média');
      return;
    }
    busy = true;
    resultText = null;
    lastOutputPath = null;
    batchReport = null;
    const useReplace = replaceOriginal && canReplaceInPlace;
    try {
      if (isAudioTool) {
        const ext = audioFormat;
        let out: string | null = null;
        if (!useReplace) {
          out = await save({
            defaultPath: `audio_traite.${ext}`,
            filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
          });
          if (!out) return;
        }
        const res = await api.audioProcess(
          files,
          out,
          {
            operation: effectiveAudioOp,
            outputFormat: audioFormat,
            bitrateKbps: bitrate,
            startSec: startSec > 0 ? startSec : null,
            durationSec: durationSec > 0 ? durationSec : null,
            volumeFactor: effectiveAudioOp === 'effects' || effectiveAudioOp === 'volume' ? volumeFactor : null,
            speedFactor: effectiveAudioOp === 'effects' ? speedFactor : null,
            reverse: effectiveAudioOp === 'effects' ? reverseAudio : null,
          },
          useReplace,
          tool.id
        );
        lastOutputPath = res;
        resultText = useReplace
          ? `Fichier remplacé directement → ${res}`
          : `Piste exportée → ${res}`;
      } else if (files.length > 1) {
        const tasks: VideoBatchTask[] = files.map((f) => {
          const cfg = autoSyncAll
            ? snapshotGlobalVideoConfig()
            : (perVideoConfig[f] ?? snapshotGlobalVideoConfig());
          const ext =
            cfg.operation === 'gif'
              ? 'gif'
              : cfg.operation === 'extract_audio'
                ? 'mp3'
                : cfg.operation === 'frames'
                  ? 'png'
                  : cfg.outputFormat;
          return {
            input: f,
            replaceOriginal: cfg.replaceOriginal && cfg.operation !== 'frames',
            options: {
              operation: cfg.operation,
              outputFormat: ext,
              crf: cfg.crf,
              codec: cfg.codec,
              hwMode: cfg.hwMode,
              speedPreset: cfg.speedPreset,
              fastTrim: cfg.fastTrim,
              startSec: cfg.startSec > 0 ? cfg.startSec : null,
              durationSec: cfg.durationSec > 0 ? cfg.durationSec : null,
              targetHeight:
                cfg.operation === 'compress'
                  ? cfg.compressHeight
                  : cfg.operation === 'resize' || cfg.operation === 'gif'
                    ? cfg.targetHeight
                    : null,
              fps: cfg.fps,
            },
          };
        });

        const needsDir = tasks.some((t) => !t.replaceOriginal || t.options.operation === 'frames');
        let outDir: string | null = null;
        if (needsDir) {
          const picked = await open({ directory: true, multiple: false });
          if (typeof picked !== 'string') return;
          outDir = picked;
        }

        const rep = await api.videoProcessBatch(tasks, outDir, parallelism, tool.id);
        batchReport = rep;
        lastOutputPath = rep.items.find((i) => i.outputPaths.length > 0)?.outputPaths[0] ?? outDir;
        const pctSaved =
          rep.totalInputBytes > 0 && rep.totalOutputBytes < rep.totalInputBytes
            ? ` (-${Math.round(((rep.totalInputBytes - rep.totalOutputBytes) / rep.totalInputBytes) * 100)}%)`
            : '';
        resultText = `${rep.succeeded}/${rep.totalVideos} vidéo(s) terminée(s) · ${fmtBytes(rep.totalInputBytes)} → ${fmtBytes(rep.totalOutputBytes)}${pctSaved}`;
      } else {
        if (effectiveVideoOp === 'frames') {
          const dir = await open({ directory: true, multiple: false });
          if (typeof dir !== 'string') return;
          const list = await api.videoProcess(
            files[0],
            dir,
            {
              operation: 'frames',
              outputFormat: 'png',
              fps,
            },
            false,
            tool.id
          );
          lastOutputPath = list[0] ?? dir;
          resultText = `${list.length} frame(s) PNG extraite(s) dans ${dir}`;
        } else {
          const ext =
            effectiveVideoOp === 'gif'
              ? 'gif'
              : effectiveVideoOp === 'extract_audio'
                ? 'mp3'
                : videoFormat;
          let out: string | null = null;
          if (!useReplace) {
            out = await save({
              defaultPath: `video_traitee.${ext}`,
              filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
            });
            if (!out) return;
          }
          const list = await api.videoProcess(
            files[0],
            out,
            {
              operation: effectiveVideoOp,
              outputFormat: ext,
              crf,
              codec,
              hwMode,
              speedPreset,
              fastTrim,
              startSec: startSec > 0 ? startSec : null,
              durationSec: durationSec > 0 ? durationSec : null,
              targetHeight:
                effectiveVideoOp === 'compress'
                  ? compressHeight
                  : effectiveVideoOp === 'resize' || effectiveVideoOp === 'gif'
                    ? targetHeight
                    : null,
              fps,
            },
            useReplace,
            tool.id
          );
          lastOutputPath = list[0];
          const prevSize = (mediaInfoMap[files[0]] ?? mediaInfo)?.fileSize ?? 0;
          try {
            const nextInfo = await api.mediaProbe(list[0]);
            if (useReplace) {
              files = [list[0]];
              mediaInfo = nextInfo;
              mediaInfoMap = { [list[0]]: nextInfo };
            }
            const gain =
              prevSize > 0 && nextInfo.fileSize < prevSize
                ? ` (-${Math.round(((prevSize - nextInfo.fileSize) / prevSize) * 100)}%)`
                : '';
            const cmp =
              prevSize > 0
                ? `${fmtBytes(prevSize)} → ${fmtBytes(nextInfo.fileSize)}${gain}`
                : fmtBytes(nextInfo.fileSize);
            resultText = useReplace
              ? `Vidéo remplacée directement (${cmp}) → ${list[0]}`
              : `Sortie générée (${cmp}) → ${list[0]}`;
          } catch {
            resultText = useReplace
              ? `Vidéo remplacée directement → ${list[0]}`
              : `Sortie générée → ${list[0]}`;
          }
        }
      }
      if (resultText) {
        appStore.notify('success', 'Traitement terminé', resultText);
        await appStore.refreshDashboard();
      }
    } catch (err) {
      appStore.notify('error', 'Erreur FFmpeg', formatBackendError(err));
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
      {#if !isAudioTool && gpuCaps && gpuCaps.detectedGpus.length > 0}
        <span class="badge badge-ready" title="Encodage accéléré par carte graphique">
          <Cpu size={12} /> GPU : {gpuCaps.detectedGpus[0]}
        </span>
      {:else}
        <span class="badge {tool.availability === 'ready' ? 'badge-ready' : 'badge-missing'}">
          {tool.availability === 'ready' ? 'FFmpeg prêt · Illimité' : 'FFmpeg requis'}
        </span>
      {/if}
    </div>

    <ToolGuideBanner toolId={tool.id} />

    <div class="panel wb-card">
      <FilePickerList
        bind:files
        multiple={!isAudioTool || effectiveAudioOp === 'merge'}
        extensions={isAudioTool
          ? ['mp3', 'wav', 'ogg', 'flac', 'm4a', 'aac', 'opus', 'mp4', 'mkv']
          : ['mp4', 'mkv', 'mov', 'webm', 'avi', 'm4v']}
        label={isAudioTool
          ? effectiveAudioOp === 'merge'
            ? 'Glissez vos fichiers audio à fusionner'
            : 'Glissez votre fichier audio'
          : 'Glissez UNE ou PLUSIEURS vidéos (sans limite de taille)'}
        onchanged={onFilesChanged}
      />

      {#if mediaInfo && files.length === 1}
        <div class="probe-box">
          <Info size={15} />
          <div class="probe-text">
            <strong>{mediaInfo.fileName}</strong> · <span class="tabular-nums">{fmtBytes(mediaInfo.fileSize)}</span> ·
            <span class="tabular-nums">{mediaInfo.durationSec.toFixed(1)}s</span> ·
            {#each mediaInfo.streams as s}
              <span class="stream-pill font-mono">
                {s.codecType}: {s.codecName}{s.width ? ` (${s.width}×${s.height})` : ''}
              </span>
            {/each}
          </div>
        </div>
      {/if}

      {#if isAudioTool}
        <div class="opt-grid">
          {#if isLegacyMedia}
            <label class="field">
              <span>Opération</span>
              <select class="select" bind:value={audioOp}>
                <option value="convert">Convertir le format</option>
                <option value="trim">Découper (plage temporelle)</option>
                <option value="effects">Effets (Volume, vitesse, inverser)</option>
                <option value="merge">Fusionner plusieurs pistes</option>
              </select>
            </label>
          {/if}

          <label class="field">
            <span>Format de sortie</span>
            <select class="select" bind:value={audioFormat}>
              <option value="mp3">MP3</option>
              <option value="wav">WAV</option>
              <option value="ogg">OGG Vorbis</option>
              <option value="flac">FLAC</option>
              <option value="aac">AAC (m4a)</option>
              <option value="opus">Opus</option>
            </select>
          </label>

          {#if effectiveAudioOp === 'convert' || effectiveAudioOp === 'merge'}
            <label class="field">
              <span>Qualité / Bitrate (kbps)</span>
              <select class="select" bind:value={bitrate}>
                <option value={128}>128 kbps (Compact)</option>
                <option value={192}>192 kbps (Standard)</option>
                <option value={256}>256 kbps (Élevé)</option>
                <option value={320}>320 kbps (Maximum MP3)</option>
              </select>
            </label>
          {/if}

          {#if effectiveAudioOp === 'trim'}
            <label class="field">
              <span>Début (secondes)</span>
              <input class="input tabular-nums" type="number" min="0" step="0.5" bind:value={startSec} />
            </label>
            <label class="field">
              <span>Durée (secondes, 0 = fin)</span>
              <input class="input tabular-nums" type="number" min="0" step="0.5" bind:value={durationSec} />
            </label>
          {/if}

          {#if effectiveAudioOp === 'effects'}
            <label class="field">
              <span>Volume ({volumeFactor.toFixed(1)}×)</span>
              <input type="range" min="0.2" max="3.0" step="0.1" bind:value={volumeFactor} />
            </label>
            <label class="field">
              <span>Vitesse de lecture ({speedFactor.toFixed(2)}×)</span>
              <input type="range" min="0.5" max="2.0" step="0.05" bind:value={speedFactor} />
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={reverseAudio} />
              <span>Inverser le sens de l’audio (areverse)</span>
            </label>
          {/if}
        </div>
      {:else}
        {#if files.length > 1}
          <div class="multi-bar">
            <div class="multi-head">
              <strong>Mode Multi-Vidéos ({files.length} vidéos sélectionnées)</strong>
              <div class="multi-controls">
                <label class="inline-check">
                  <input type="checkbox" bind:checked={autoSyncAll} />
                  <span>Tout remplir en même temps</span>
                </label>
                {#if !autoSyncAll}
                  <button type="button" class="btn btn-secondary btn-xs" onclick={applyGlobalToAllVideos}>
                    <CopyCheck size={13} /> Appliquer à toutes
                  </button>
                {/if}
                <button type="button" class="btn btn-secondary btn-xs" onclick={() => (showPerVideo = !showPerVideo)}>
                  {showPerVideo ? 'Masquer détails' : 'Personnaliser chaque vidéo'}
                </button>
              </div>
            </div>
          </div>
        {/if}

        <div class="opt-grid">
          {#if isLegacyMedia}
            <label class="field">
              <span>Opération vidéo</span>
              <select class="select" bind:value={videoOp}>
                <option value="compress">Compresser (GPU / H.264)</option>
                <option value="convert">Convertir le conteneur</option>
                <option value="trim">Découper (plage temporelle)</option>
                <option value="resize">Redimensionner (720p / 1080p)</option>
                <option value="gif">Créer un GIF</option>
                <option value="frames">Extraire Frames (PNG)</option>
                <option value="extract_audio">Extraire Audio (MP3)</option>
              </select>
            </label>
          {/if}

          {#if effectiveVideoOp === 'compress' || effectiveVideoOp === 'convert' || effectiveVideoOp === 'resize' || (effectiveVideoOp === 'trim' && !fastTrim)}
            <label class="field">
              <span>Format de sortie</span>
              <select class="select" bind:value={videoFormat}>
                <option value="mp4">MP4 (universel)</option>
                <option value="mkv">MKV</option>
                <option value="mov">MOV</option>
                <option value="webm">WebM (VP9)</option>
              </select>
            </label>
          {/if}

          {#if effectiveVideoOp === 'compress' || effectiveVideoOp === 'resize'}
            <label class="field">
              <span>Codec vidéo</span>
              <select class="select" bind:value={codec}>
                <option value="h264">H.264 (Compatibilité maximale)</option>
                <option value="hevc">H.265 / HEVC (~35% plus compact)</option>
              </select>
            </label>
            <label class="field">
              <span>Accélération matérielle (Carte graphique)</span>
              <select class="select" bind:value={hwMode}>
                <option value="auto">
                  Auto GPU ({gpuCaps?.h264Encoder ?? 'CPU rapide'})
                </option>
                <option value="nvenc">NVIDIA NVENC (RTX/GTX)</option>
                <option value="amf">AMD Radeon AMF</option>
                <option value="qsv">Intel QuickSync</option>
                <option value="cpu">CPU multi-cœurs uniquement</option>
              </select>
            </label>
          {/if}

          {#if effectiveVideoOp === 'compress'}
            <label class="field">
              <span>Résolution cible</span>
              <select class="select" bind:value={compressHeight}>
                <option value={null}>Conserver l’origine</option>
                <option value={1080}>1080p (Full HD)</option>
                <option value={720}>720p (HD — plus léger & rapide)</option>
                <option value={480}>480p (SD)</option>
                <option value={360}>360p (Compact)</option>
              </select>
            </label>
            <label class="field">
              <span>Qualité CRF ({crf} — 26 recommandé)</span>
              <input type="range" min="16" max="38" bind:value={crf} />
            </label>
          {/if}

          {#if effectiveVideoOp === 'resize' || effectiveVideoOp === 'gif'}
            <label class="field">
              <span>Hauteur cible</span>
              <select class="select" bind:value={targetHeight}>
                <option value={1080}>1080p</option>
                <option value={720}>720p (HD)</option>
                <option value={480}>480p</option>
                <option value={360}>360p</option>
              </select>
            </label>
          {/if}

          {#if effectiveVideoOp === 'frames' || effectiveVideoOp === 'gif'}
            <label class="field">
              <span>Images / seconde (FPS)</span>
              <input class="input tabular-nums" type="number" min="1" max="30" bind:value={fps} />
            </label>
          {/if}

          {#if effectiveVideoOp === 'trim' || effectiveVideoOp === 'gif'}
            <label class="field"><span>Début (secondes)</span><input class="input tabular-nums" type="number" min="0" step="0.5" bind:value={startSec} /></label>
            <label class="field"><span>Durée (secondes, 0 = fin)</span><input class="input tabular-nums" type="number" min="0" step="0.5" bind:value={durationSec} /></label>
          {/if}

          {#if effectiveVideoOp === 'trim'}
            <label class="check">
              <input type="checkbox" bind:checked={fastTrim} />
              <span>Coupe instantanée sans ré-encodage (-c copy)</span>
            </label>
          {/if}

          {#if files.length > 1}
            <label class="field">
              <span>Vidéos en même temps</span>
              <select class="select" bind:value={parallelism}>
                <option value={1}>1 à la fois</option>
                <option value={2}>2 en parallèle (Recommandé)</option>
                <option value={3}>3 en parallèle</option>
                <option value={4}>4 en parallèle (Max GPU/CPU)</option>
              </select>
            </label>
          {/if}
        </div>

        {#if files.length > 1 && showPerVideo}
          <div class="per-video-list">
            {#each files as f (f)}
              {@const cfg = perVideoConfig[f]}
              {@const info = mediaInfoMap[f]}
              {#if cfg}
                <div class="pv-row">
                  <div class="pv-title">
                    <span class="font-mono">{f.split(/[/\\]/).pop()}</span>
                    {#if info}
                      <span class="pv-sub tabular-nums">
                        {fmtBytes(info.fileSize)} · {info.durationSec.toFixed(1)}s
                      </span>
                    {/if}
                  </div>
                  <div class="pv-edits">
                    <input
                      class="input pv-num tabular-nums"
                      type="number"
                      min="0"
                      step="0.5"
                      title="Début (s)"
                      placeholder="Début s"
                      value={cfg.startSec}
                      oninput={(e) => {
                        autoSyncAll = false;
                        perVideoConfig = {
                          ...perVideoConfig,
                          [f]: { ...cfg, startSec: Number((e.target as HTMLInputElement).value) || 0 },
                        };
                      }}
                    />
                    <input
                      class="input pv-num tabular-nums"
                      type="number"
                      min="0"
                      step="0.5"
                      title="Durée (s, 0 = fin)"
                      placeholder="Durée s"
                      value={cfg.durationSec}
                      oninput={(e) => {
                        autoSyncAll = false;
                        perVideoConfig = {
                          ...perVideoConfig,
                          [f]: {
                            ...cfg,
                            durationSec: Number((e.target as HTMLInputElement).value) || 0,
                          },
                        };
                      }}
                    />
                    {#if cfg.operation !== 'frames'}
                      <label class="inline-check">
                        <input
                          type="checkbox"
                          checked={cfg.replaceOriginal}
                          onchange={(e) => {
                            autoSyncAll = false;
                            perVideoConfig = {
                              ...perVideoConfig,
                              [f]: {
                                ...cfg,
                                replaceOriginal: (e.target as HTMLInputElement).checked,
                              },
                            };
                          }}
                        />
                        <span>Remplacer</span>
                      </label>
                    {/if}
                  </div>
                </div>
              {/if}
            {/each}
          </div>
        {/if}
      {/if}

      {#if estimate}
        <div class="estimate-card">
          <div class="estimate-head">
            <span>Aperçu estimé avant validation</span>
            <span class="tabular-nums">
              {fmtBytes(estimate.inputBytes)} → ~{fmtBytes(estimate.minBytes)} – {fmtBytes(estimate.maxBytes)}
            </span>
          </div>
          <div class="estimate-metrics">
            <span>{estimate.summary}</span>
          </div>
        </div>
      {/if}

      {#if canReplaceInPlace}
        <label class="replace-toggle" class:active={replaceOriginal}>
          <input type="checkbox" bind:checked={replaceOriginal} />
          <span>
            <strong>Remplacer le(s) fichier(s) d’origine directement</strong> (écriture sécurisée dans le même dossier puis suppression après validation)
          </span>
        </label>
      {/if}

      <ActiveJobProgress toolId={tool.id} />

      <div class="wb-actions">
        <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
          Annuler
        </button>
        <button type="button" class="btn btn-primary" disabled={busy || !files.length} onclick={run}>
          <Play size={15} /> {primaryCtaLabel}
        </button>
      </div>

      {#if resultText}
        <div class="result-banner">
          <CheckCircle2 size={16} />
          <span style="flex:1">{resultText}</span>
          {#if lastOutputPath}
            <button type="button" class="btn btn-secondary btn-xs" onclick={() => api.revealInExplorer(lastOutputPath!)}>
              <FolderOpen size={13} /> Ouvrir dossier
            </button>
          {/if}
        </div>
      {/if}

      {#if batchReport}
        <ul class="batch-results">
          {#each batchReport.items as item}
            <li class="br-item" class:err={!item.success}>
              <span class="font-mono">{item.inputPath.split(/[/\\]/).pop()}</span>
              {#if item.success}
                <span class="tabular-nums">{fmtBytes(item.inputBytes)} → {fmtBytes(item.outputBytes)}</span>
              {:else}
                <span class="br-err"><AlertTriangle size={13} /> {item.error}</span>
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
    max-width: 960px;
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
  .probe-box {
    display: flex; align-items: center; gap: 10px; padding: 10px 12px;
    border-radius: var(--radius-sm); background: var(--bg-elevated); font-size: 12.5px;
  }
  .probe-text { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .stream-pill {
    padding: 2px 7px; border-radius: 4px; background: var(--bg-input); font-size: 11px; color: var(--text-secondary);
  }
  .multi-bar {
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--accent-ring);
  }
  .multi-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 12.5px;
  }
  .multi-controls {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .inline-check {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .per-video-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 240px;
    overflow-y: auto;
    padding: 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }
  .pv-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
  }
  .pv-title {
    display: flex;
    flex-direction: column;
    font-size: 12px;
    min-width: 180px;
    flex: 1;
  }
  .pv-sub {
    font-size: 11px;
    color: var(--text-muted);
  }
  .pv-edits {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .pv-num {
    width: 78px;
    min-height: 30px;
    padding: 3px 8px;
    font-size: 12px;
  }
  .opt-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 12px; }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--text-secondary); }
  .check { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--text-primary); }
  .wb-actions { display: flex; justify-content: flex-end; gap: 10px; }
  .result-banner {
    display: flex; align-items: center; gap: 10px; padding: 12px 14px;
    border-radius: var(--radius-sm); background: var(--success-soft); color: var(--success); font-size: 13px;
  }
  .batch-results {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .br-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    font-size: 12px;
  }
  .br-item.err { border: 1px solid var(--danger); }
  .br-err { display: inline-flex; align-items: center; gap: 5px; color: var(--danger); }
</style>
