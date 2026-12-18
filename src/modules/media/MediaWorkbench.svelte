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
    type VideoCompressSampleResult,
  } from '$lib/services/tauri';
  import FilePickerList from '$lib/components/FilePickerList.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import BeforeAfterSlider from '$lib/components/BeforeAfterSlider.svelte';
  import SizeDeltaBanner from '$lib/components/SizeDeltaBanner.svelte';
  import PresetChips, { type PresetOption } from '$lib/components/PresetChips.svelte';
  import {
    ArrowLeft,
    Play,
    CheckCircle2,
    AlertTriangle,
    Info,
    FolderOpen,
    CopyCheck,
    Cpu,
    FlaskConical,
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
    compressionLevel: 'light' | 'balanced' | 'strong' | 'custom';
    targetSizeMb: number;
    cropAspect: string;
    rotateDeg: number;
    flipH: boolean;
    flipV: boolean;
    playbackSpeed: number;
  }

  let tool = $derived(appStore.activeToolDescriptor);
  let files = $state<string[]>([]);
  let busy = $state(false);
  let resultText = $state<string | null>(null);
  let resultIncreased = $state(false);
  let lastOutputPath = $state<string | null>(null);
  let lastBeforeBytes = $state(0);
  let lastAfterBytes = $state(0);
  let mediaInfo = $state<MediaInfo | null>(null);
  let mediaInfoMap = $state<Record<string, MediaInfo>>({});
  let gpuCaps = $state<GpuMediaCapabilities | null>(null);
  let replaceOriginal = $state(false);
  let skipIfLarger = $state(true);
  let sampleLoading = $state(false);
  let sampleResult = $state<VideoCompressSampleResult | null>(null);

  // Audio opts
  let audioOp = $state('convert');
  let audioFormat = $state('mp3');
  let bitrate = $state(192);
  let startSec = $state(0);
  let durationSec = $state(0);
  let volumeFactor = $state(1.0);
  let speedFactor = $state(1.0);
  let reverseAudio = $state(false);
  let normalizeAudio = $state(false);
  let fadeInSec = $state(0);
  let fadeOutSec = $state(0);
  let noiseReduce = $state(false);
  let voiceClarity = $state(false);
  let bassBoost = $state(false);
  let trimSilence = $state(false);
  let audioChannels = $state<number | null>(null);

  // Video opts
  let videoOp = $state('compress');
  let videoFormat = $state('mp4');
  let crf = $state(26);
  let codec = $state('h264');
  let hwMode = $state('auto');
  let speedPreset = $state('auto');
  let fastTrim = $state(true);
  let subFormat = $state('srt');
  let compressHeight = $state<number | null>(null);
  let targetHeight = $state(720);
  let fps = $state(12);
  let compressionLevel = $state<'light' | 'balanced' | 'strong' | 'custom'>('balanced');
  let targetSizeMb = $state(0);
  let cropAspect = $state('none');
  let vidRotateDeg = $state(0);
  let vidFlipH = $state(false);
  let vidFlipV = $state(false);
  let playbackSpeed = $state(1.0);
  let activeVideoPreset = $state('balanced');
  let activeAudioPreset = $state('mp3_192');

  const videoCompressPresets: PresetOption[] = [
    { id: 'balanced', label: 'Équilibré (Recommandé)', hint: 'H.264 · CRF 26 · Rapide GPU' },
    { id: 'discord', label: 'Discord / Web < 25 Mo', hint: 'MP4 720p · Cible 20 Mo · AAC 96k' },
    { id: 'compact_hevc', label: 'Ultra-Compact H.265', hint: 'HEVC · -35% poids · 720p' },
    { id: 'compact_av1', label: 'AV1 Nouvelle Génération', hint: 'AV1 NVENC/QSV/SVT · CRF 30' },
    { id: 'mobile_480', label: 'Mobile / Partage 480p', hint: 'H.264 480p · CRF 28 · Léger' },
    { id: 'archive', label: 'Qualité Archive HD', hint: 'H.264 · CRF 20 · Origine intacte' },
  ];

  const audioPresets: PresetOption[] = [
    { id: 'mp3_192', label: 'Équilibré MP3', hint: 'MP3 192 kbps · Universel' },
    { id: 'voice_96', label: 'Voix / Podcast Compact', hint: 'MP3 96 kbps · Poids mini' },
    { id: 'opus_112', label: 'Opus Ultra-Compact', hint: 'Opus 112 kbps · Haute efficacité' },
    { id: 'mp3_320', label: 'MP3 Haute Fidélité', hint: 'MP3 320 kbps · Qualité max' },
    { id: 'flac', label: 'FLAC Sans perte', hint: 'Lossless · Archive audio' },
  ];

  function applyVideoPreset(id: string) {
    activeVideoPreset = id;
    videoFormat = 'mp4';
    if (id === 'balanced') {
      codec = 'h264';
      compressionLevel = 'balanced';
      crf = 26;
      compressHeight = null;
      targetSizeMb = 0;
    } else if (id === 'discord') {
      codec = 'h264';
      compressionLevel = 'strong';
      crf = 30;
      compressHeight = 720;
      targetSizeMb = 20;
    } else if (id === 'compact_hevc') {
      codec = 'hevc';
      compressionLevel = 'strong';
      crf = 29;
      compressHeight = 720;
      targetSizeMb = 0;
    } else if (id === 'compact_av1') {
      codec = 'av1';
      compressionLevel = 'balanced';
      crf = 30;
      compressHeight = 1080;
      targetSizeMb = 0;
    } else if (id === 'mobile_480') {
      codec = 'h264';
      compressionLevel = 'strong';
      crf = 28;
      compressHeight = 480;
      targetSizeMb = 0;
    } else if (id === 'archive') {
      codec = 'h264';
      compressionLevel = 'light';
      crf = 20;
      compressHeight = null;
      targetSizeMb = 0;
    }
  }

  function applyAudioPreset(id: string) {
    activeAudioPreset = id;
    if (id === 'voice_96') {
      audioFormat = 'mp3';
      bitrate = 96;
    } else if (id === 'mp3_192') {
      audioFormat = 'mp3';
      bitrate = 192;
    } else if (id === 'mp3_320') {
      audioFormat = 'mp3';
      bitrate = 320;
    } else if (id === 'opus_112') {
      audioFormat = 'opus';
      bitrate = 112;
    } else if (id === 'flac') {
      audioFormat = 'flac';
      bitrate = 320;
    }
  }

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
      case 'video.merge':
        return 'merge';
      case 'video.mute':
        return 'mute';
      case 'video.enhance':
        return 'enhance';
      case 'video.subtitles':
        return 'subtitles';
      case 'video.edit':
        return 'edit';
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
    resultIncreased = false;
    lastOutputPath = null;
    lastBeforeBytes = 0;
    lastAfterBytes = 0;
    mediaInfo = null;
    mediaInfoMap = {};
    perVideoConfig = {};
    batchReport = null;
    sampleResult = null;
  });

  // Invalidate any 3s preview sample when compression/edit settings change
  $effect(() => {
    void [
      files.length,
      videoFormat,
      codec,
      hwMode,
      compressHeight,
      crf,
      compressionLevel,
      targetSizeMb,
      cropAspect,
      vidRotateDeg,
      vidFlipH,
      vidFlipV,
      playbackSpeed,
    ];
    sampleResult = null;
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
      compressionLevel,
      targetSizeMb,
      cropAspect,
      rotateDeg: vidRotateDeg,
      flipH: vidFlipH,
      flipV: vidFlipV,
      playbackSpeed,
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
      compressionLevel,
      targetSizeMb,
      cropAspect,
      rotateDeg: vidRotateDeg,
      flipH: vidFlipH,
      flipV: vidFlipV,
      playbackSpeed,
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
    isAudioTool
      ? effectiveAudioOp !== 'merge'
      : effectiveVideoOp !== 'frames' && effectiveVideoOp !== 'merge' && effectiveVideoOp !== 'subtitles'
  );

  let primaryCtaLabel = $derived.by(() => {
    if (busy) return 'Traitement FFmpeg en cours...';
    if (!isAudioTool && effectiveVideoOp === 'merge') {
      return `Fusionner (${files.length} vidéos)`;
    }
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
      case 'video.merge':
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
      case 'video.mute':
        return 'Supprimer Audio';
      case 'video.enhance':
        return 'Améliorer Vidéo';
      case 'video.subtitles':
        return 'Extraire Sous-titres';
      case 'video.edit':
        return 'Appliquer modifications';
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
    const srcKbps =
      effDur > 0.5 && baseBytes > 0
        ? Math.round((baseBytes * 8) / effDur / 1000)
        : Math.round((info.bitRate || 0) / 1000);

    if (cfg.operation === 'frames') {
      const count = Math.max(1, Math.ceil(effDur * cfg.fps));
      return {
        headline: `~${count} PNG`,
        summary: `${count} images extraites en ${srcW}×${srcH} px à ${cfg.fps} FPS.`,
        note: null as string | null,
        warn: false,
      };
    }
    if (cfg.operation === 'extract_audio') {
      const est = (effDur * 192 * 1000) / 8;
      return {
        headline: `~${fmtBytes(est)}`,
        summary: `Piste audio MP3 stéréo (${effDur.toFixed(1)}s à 192 kbps).`,
        note: null as string | null,
        warn: false,
      };
    }
    if (cfg.operation === 'gif') {
      const estW = Math.round((srcW * cfg.targetHeight) / Math.max(1, srcH));
      const frames = Math.max(1, Math.ceil(effDur * cfg.fps));
      const est = frames * estW * cfg.targetHeight * 0.16;
      return {
        headline: `~${fmtBytes(est)}`,
        summary: `GIF ${estW}×${cfg.targetHeight} px · ${cfg.fps} FPS (~${frames} images).`,
        note: null as string | null,
        warn: false,
      };
    }
    if (cfg.operation === 'compress') {
      const upscaleSkipped =
        cfg.compressHeight !== null && srcH > 0 && srcH <= cfg.compressHeight;
      const effH =
        cfg.compressHeight && srcH > 0 ? Math.min(srcH, cfg.compressHeight) : srcH;
      const effW = effH === srcH ? srcW : Math.round((srcW * effH) / Math.max(1, srcH));
      const srcVideoKbps = Math.max(80, srcKbps - 128);
      const effCrf =
        cfg.compressionLevel === 'light'
          ? 21
          : cfg.compressionLevel === 'balanced'
            ? 26
            : cfg.compressionLevel === 'strong'
              ? 31
              : cfg.crf;
      const capRatio = Math.min(0.9, Math.max(0.24, 1.02 - (effCrf - 16) * 0.032));
      const videoKbpsCap = Math.max(140, Math.round(srcVideoKbps * capRatio));
      const audioKbps = cfg.compressionLevel === 'strong' || cfg.targetSizeMb > 0 ? 96 : 128;
      const targetTotalKbps = videoKbpsCap + audioKbps;
      let targetCapBytes =
        effDur > 0.5
          ? Math.min(baseBytes * 0.96, (targetTotalKbps * 1000 * effDur) / 8)
          : baseBytes * capRatio;
      if (cfg.targetSizeMb > 0) {
        targetCapBytes = Math.min(targetCapBytes, cfg.targetSizeMb * 1024 * 1024);
      }
      const savedPct =
        baseBytes > 0
          ? Math.max(0, Math.round(((baseBytes - targetCapBytes) / baseBytes) * 100))
          : 0;
      const resText = upscaleSkipped
        ? `${srcW}×${srcH} px (origine conservée — déjà ≤ ${cfg.compressHeight}p)`
        : `${effW}×${effH} px`;
      const encoderTxt =
        cfg.hwMode === 'cpu'
          ? cfg.codec === 'hevc'
            ? 'CPU libx265'
            : 'CPU libx264'
          : cfg.hwMode === 'auto'
            ? (cfg.codec === 'hevc' ? gpuCaps?.hevcEncoder : gpuCaps?.h264Encoder) ??
              'CPU rapide'
            : `${cfg.codec.toUpperCase()} (${cfg.hwMode.toUpperCase()})`;
      const lowBitrateSource = srcKbps > 0 && srcKbps < 650;
      const note =
        cfg.targetSizeMb > 0
          ? `Mode poids cible : encodage calibré pour viser ≤ ${cfg.targetSizeMb} Mo (audio AAC ${audioKbps} kbps).`
          : lowBitrateSource
            ? `Source déjà très compressée (${srcKbps} kbps). Plafond FFmpeg activé à ${videoKbpsCap} kbps (-${savedPct}% max) ; lancez un test réel 3s ci-dessous pour mesurer le résultat exact.`
            : `Plafond vidéo ${videoKbpsCap} kbps (source ${srcKbps} kbps) · Aucun agrandissement appliqué.`;
      return {
        headline: `${fmtBytes(baseBytes)} → ≤ ${fmtBytes(targetCapBytes)} (-${savedPct}% max)`,
        summary: `${encoderTxt} · CRF ${effCrf} · ${resText} · ${effDur.toFixed(0)}s`,
        note,
        warn: lowBitrateSource && effCrf < 26 && cfg.targetSizeMb <= 0,
        beforeBytes: Math.round(baseBytes),
        afterBytes: Math.round(targetCapBytes),
      };
    }
    if (cfg.operation === 'edit') {
      const edits: string[] = [];
      if (cfg.cropAspect !== 'none') edits.push(`Recadrage ${cfg.cropAspect}`);
      if (cfg.rotateDeg !== 0) edits.push(`Rotation ${cfg.rotateDeg}°`);
      if (cfg.flipH) edits.push('Miroir H');
      if (cfg.flipV) edits.push('Miroir V');
      if (Math.abs(cfg.playbackSpeed - 1.0) > 0.02) edits.push(`Vitesse ${cfg.playbackSpeed.toFixed(2)}×`);
      const speedAdj = cfg.playbackSpeed > 0.1 ? 1 / cfg.playbackSpeed : 1;
      const est = baseBytes * speedAdj * 0.92;
      return {
        headline: `${fmtBytes(baseBytes)} → ~${fmtBytes(est)}`,
        summary: edits.length > 0 ? edits.join(' · ') : 'Sélectionnez au moins une transformation ci-dessus',
        note: 'Utilise le test 3s ci-dessous pour comparer visuellement Avant / Après avant export.',
        warn: false,
        beforeBytes: Math.round(baseBytes),
        afterBytes: Math.round(est),
      };
    }
    if (cfg.operation === 'resize') {
      const estW = Math.round((srcW * cfg.targetHeight) / Math.max(1, srcH));
      const scaleArea = (cfg.targetHeight * cfg.targetHeight) / Math.max(1, srcH * srcH);
      const est = baseBytes * Math.min(1.15, Math.max(0.2, scaleArea));
      return {
        headline: `~${fmtBytes(est)}`,
        summary: `Résolution cible ${estW}×${cfg.targetHeight} px (${cfg.codec.toUpperCase()}) · ${effDur.toFixed(1)}s`,
        note: null as string | null,
        warn: srcH > 0 && cfg.targetHeight > srcH,
      };
    }
    if (cfg.operation === 'mute') {
      return {
        headline: `${fmtBytes(baseBytes)} (flux vidéo copié sans perte)`,
        summary: `Suppression audio instantanée (-c:v copy -an) · ${effDur.toFixed(1)}s`,
        note: 'Aucune ré-encodage vidéo : rapide et poids légèrement réduit.',
        warn: false,
      };
    }
    if (cfg.operation === 'subtitles') {
      return {
        headline: 'Fichier sous-titres texte',
        summary: `Extraction piste 0:s:0 vers ${subFormat.toUpperCase()}`,
        note: null as string | null,
        warn: false,
      };
    }
    if (cfg.operation === 'enhance') {
      return {
        headline: `~${fmtBytes(baseBytes * 0.85)}`,
        summary: `Désentrelacement yadif · Débruitage · Normalisation audio EBU R128 (${cfg.codec.toUpperCase()})`,
        note: 'Traitement qualitatif complet avec encodage matériel si disponible.',
        warn: false,
      };
    }
    if (cfg.operation === 'trim') {
      return {
        headline: `~${fmtBytes(baseBytes)}`,
        summary: `${cfg.fastTrim ? 'Coupe instantanée sans ré-encodage' : 'Découpe ré-encodée'} · ${effDur.toFixed(1)}s`,
        note: null as string | null,
        warn: false,
      };
    }
    return {
      headline: `~${fmtBytes(baseBytes * 0.95)}`,
      summary: `${cfg.outputFormat.toUpperCase()} · ${srcW}×${srcH} px · ${effDur.toFixed(1)}s`,
      note: null as string | null,
      warn: false,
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
        headline: `${fmtBytes(mediaInfo.fileSize)} → ~${fmtBytes(est)}`,
        summary: `${effDur.toFixed(1)}s · ${audioFormat.toUpperCase()} à ${bitrate} kbps`,
        note: null as string | null,
        warn: false,
      };
    }

    if (files.length === 1) {
      const info = mediaInfoMap[files[0]] ?? mediaInfo;
      if (!info) return null;
      const cfg = perVideoConfig[files[0]] ?? snapshotGlobalVideoConfig();
      return estimateForSingleVideo(info, cfg);
    }

    let totalIn = 0;
    let probedCount = 0;
    let totalDur = 0;
    for (const f of files) {
      const info = mediaInfoMap[f];
      if (!info) continue;
      probedCount += 1;
      totalIn += info.fileSize;
      totalDur += info.durationSec || 0;
    }
    if (probedCount === 0) return null;
    return {
      headline: `${fmtBytes(totalIn)} au total`,
      summary: `${probedCount} vidéo(s) · durée totale ${totalDur.toFixed(0)}s · ×${parallelism} en parallèle`,
      note: 'Utilisez le test réel 3s sur la 1ʳᵉ vidéo pour valider votre réglage CRF/GPU avant de lancer le lot.',
      warn: false,
    };
  });

  async function runSampleTest() {
    if (files.length === 0 || (effectiveVideoOp !== 'compress' && effectiveVideoOp !== 'edit')) return;
    sampleLoading = true;
    sampleResult = null;
    try {
      sampleResult = await api.videoPreviewCompress(files[0], {
        operation: effectiveVideoOp,
        outputFormat: videoFormat,
        crf,
        codec,
        hwMode,
        speedPreset,
        targetHeight: effectiveVideoOp === 'compress' ? compressHeight : null,
        skipIfLarger,
        compressionLevel,
        targetSizeMb: targetSizeMb > 0 ? targetSizeMb : null,
        cropAspect,
        rotateDeg: vidRotateDeg,
        flipH: vidFlipH,
        flipV: vidFlipV,
        playbackSpeed,
      });
    } catch (e) {
      appStore.notify('error', formatBackendError(e));
    } finally {
      sampleLoading = false;
    }
  }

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
    resultIncreased = false;
    lastOutputPath = null;
    lastBeforeBytes = 0;
    lastAfterBytes = 0;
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
            normalize: effectiveAudioOp === 'effects' ? normalizeAudio : null,
            fadeInSec: effectiveAudioOp === 'effects' && fadeInSec > 0 ? fadeInSec : null,
            fadeOutSec: effectiveAudioOp === 'effects' && fadeOutSec > 0 ? fadeOutSec : null,
            noiseReduce: effectiveAudioOp === 'effects' ? noiseReduce : null,
            voiceClarity: effectiveAudioOp === 'effects' ? voiceClarity : null,
            bassBoost: effectiveAudioOp === 'effects' ? bassBoost : null,
            trimSilence: effectiveAudioOp === 'effects' ? trimSilence : null,
            channels: audioChannels,
          },
          useReplace,
          tool.id
        );
        lastOutputPath = res;
        resultText = useReplace
          ? `Fichier remplacé directement → ${res}`
          : `Piste exportée → ${res}`;
      } else if (effectiveVideoOp === 'merge') {
        if (files.length < 2) {
          appStore.notify('warning', 'Sélectionnez au moins 2 vidéos à fusionner');
          return;
        }
        const ext = videoFormat;
        const out = await save({
          defaultPath: `videos_fusionnees.${ext}`,
          filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
        });
        if (!out) return;
        const mergedPath = await api.videoMerge(
          files,
          out,
          {
            operation: 'merge',
            outputFormat: ext,
            codec,
            hwMode,
            fastTrim,
            targetHeight: compressHeight,
          },
          tool.id
        );
        lastOutputPath = mergedPath;
        resultText = `${files.length} vidéos fusionnées → ${mergedPath}`;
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
                  : cfg.operation === 'subtitles'
                    ? subFormat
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
              skipIfLarger,
              compressionLevel: cfg.compressionLevel,
              targetSizeMb: cfg.targetSizeMb > 0 ? cfg.targetSizeMb : null,
              cropAspect: cfg.cropAspect,
              rotateDeg: cfg.rotateDeg,
              flipH: cfg.flipH,
              flipV: cfg.flipV,
              playbackSpeed: cfg.playbackSpeed,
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
        lastBeforeBytes = rep.totalInputBytes;
        lastAfterBytes = rep.totalOutputBytes;
        lastOutputPath = rep.items.find((i) => i.outputPaths.length > 0)?.outputPaths[0] ?? outDir;
        let deltaTag = '';
        if (rep.totalInputBytes > 0 && rep.totalOutputBytes > 0) {
          const diffPct = Math.round(
            ((rep.totalOutputBytes - rep.totalInputBytes) / rep.totalInputBytes) * 100
          );
          if (diffPct > 0) {
            resultIncreased = true;
            deltaTag = ` (+${diffPct}% — plus lourd !)`;
          } else if (diffPct < 0) {
            deltaTag = ` (${diffPct}%)`;
          }
        }
        resultText = `${rep.succeeded}/${rep.totalVideos} vidéo(s) terminée(s) · ${fmtBytes(rep.totalInputBytes)} → ${fmtBytes(rep.totalOutputBytes)}${deltaTag}`;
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
                : effectiveVideoOp === 'subtitles'
                  ? subFormat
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
              skipIfLarger,
              compressionLevel,
              targetSizeMb: targetSizeMb > 0 ? targetSizeMb : null,
              cropAspect,
              rotateDeg: vidRotateDeg,
              flipH: vidFlipH,
              flipV: vidFlipV,
              playbackSpeed,
            },
            useReplace,
            tool.id
          );
          lastOutputPath = list[0];
          const prevSize = (mediaInfoMap[files[0]] ?? mediaInfo)?.fileSize ?? 0;
          try {
            const nextInfo = await api.mediaProbe(list[0]);
            lastBeforeBytes = prevSize;
            lastAfterBytes = nextInfo.fileSize;
            if (useReplace) {
              files = [list[0]];
              mediaInfo = nextInfo;
              mediaInfoMap = { [list[0]]: nextInfo };
            }
            let delta = '';
            if (prevSize > 0) {
              const diffPct = Math.round(((nextInfo.fileSize - prevSize) / prevSize) * 100);
              if (diffPct > 0) {
                resultIncreased = true;
                delta = ` (+${diffPct}% — plus lourd que l'original)`;
              } else {
                delta = ` (${diffPct}% économisés)`;
              }
            }
            const cmp =
              prevSize > 0
                ? `${fmtBytes(prevSize)} → ${fmtBytes(nextInfo.fileSize)}${delta}`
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
        {#if effectiveAudioOp === 'convert' || effectiveAudioOp === 'merge'}
          <PresetChips
            title="Modes prédéfinis Audio"
            items={audioPresets}
            activeId={activeAudioPreset}
            onselect={applyAudioPreset}
          />
        {/if}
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
                <option value={96}>96 kbps (Voix / Ultra-compact)</option>
                <option value={112}>112 kbps (Opus / Compact)</option>
                <option value={128}>128 kbps (Compact)</option>
                <option value={192}>192 kbps (Standard)</option>
                <option value={256}>256 kbps (Élevé)</option>
                <option value={320}>320 kbps (Maximum)</option>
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
            <label class="field">
              <span>Fondu entrée (s)</span>
              <input class="input tabular-nums" type="number" min="0" max="15" step="0.5" bind:value={fadeInSec} />
            </label>
            <label class="field">
              <span>Fondu sortie (s)</span>
              <input class="input tabular-nums" type="number" min="0" max="15" step="0.5" bind:value={fadeOutSec} />
            </label>
            <label class="field">
              <span>Canaux audio</span>
              <select class="select" bind:value={audioChannels}>
                <option value={null}>Conserver d’origine</option>
                <option value={1}>Mono (voix / fichier léger)</option>
                <option value={2}>Stéréo (2 canaux)</option>
              </select>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={normalizeAudio} />
              <span>Normaliser le volume (EBU R128)</span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={noiseReduce} />
              <span>Réduction de bruit de fond (afftdn)</span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={voiceClarity} />
              <span>Clarté Voix / Podcast (EQ + Compresseur)</span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={bassBoost} />
              <span>Boost Basses (+5 dB @110 Hz)</span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={trimSilence} />
              <span>Couper les silences automatiquement</span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={reverseAudio} />
              <span>Inverser le sens de l’audio (areverse)</span>
            </label>
          {/if}
        </div>
      {:else}
        {#if effectiveVideoOp === 'compress'}
          <PresetChips
            title="Modes de compression Vidéo prédéfinis (1 clic)"
            items={videoCompressPresets}
            activeId={activeVideoPreset}
            onselect={applyVideoPreset}
          />
        {/if}

        {#if files.length > 1 && effectiveVideoOp !== 'merge'}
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
                <option value="enhance">Améliorer & Stabiliser (yadif + R128)</option>
                <option value="mute">Supprimer piste audio (-an)</option>
                <option value="merge">Fusionner plusieurs vidéos</option>
                <option value="gif">Créer un GIF</option>
                <option value="frames">Extraire Frames (PNG)</option>
                <option value="extract_audio">Extraire Audio (MP3)</option>
                <option value="subtitles">Extraire Sous-titres (SRT/VTT)</option>
              </select>
            </label>
          {/if}

          {#if effectiveVideoOp === 'subtitles'}
            <label class="field">
              <span>Format sous-titres</span>
              <select class="select" bind:value={subFormat}>
                <option value="srt">SubRip (.srt)</option>
                <option value="vtt">WebVTT (.vtt)</option>
              </select>
            </label>
          {/if}

          {#if effectiveVideoOp === 'compress' || effectiveVideoOp === 'convert' || effectiveVideoOp === 'resize' || effectiveVideoOp === 'enhance' || effectiveVideoOp === 'merge' || (effectiveVideoOp === 'trim' && !fastTrim)}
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

          {#if effectiveVideoOp === 'compress' || effectiveVideoOp === 'resize' || effectiveVideoOp === 'enhance' || effectiveVideoOp === 'merge' || effectiveVideoOp === 'edit'}
            <label class="field">
              <span>Codec vidéo</span>
              <select class="select" bind:value={codec}>
                <option value="h264">H.264 / AVC (Universel)</option>
                <option value="hevc">H.265 / HEVC (Ultra-compact)</option>
                <option value="av1">AV1 (NVENC/QSV/SVT Nouvelle Génération)</option>
                <option value="vp9">VP9 (CPU / WebM)</option>
              </select>
            </label>
            <label class="field">
              <span>Encodeur GPU / CPU</span>
              <select class="select" bind:value={hwMode}>
                <option value="auto">
                  Auto GPU ({gpuCaps?.h264Encoder ?? gpuCaps?.hevcEncoder ?? gpuCaps?.av1Encoder ?? 'CPU multi-cœurs'})
                </option>
                <option value="nvenc">NVIDIA NVENC (H.264 / HEVC / AV1)</option>
                <option value="amf">AMD Radeon AMF (H.264 / HEVC / AV1)</option>
                <option value="qsv">Intel QuickSync QSV (H.264 / HEVC / AV1)</option>
                <option value="videotoolbox">Apple VideoToolbox (macOS GPU)</option>
                <option value="cpu">CPU multi-cœurs (libx264 / x265 / SVT-AV1 / VP9)</option>
              </select>
            </label>
            <label class="field">
              <span>Vitesse encodeur (Preset GPU/CPU)</span>
              <select class="select" bind:value={speedPreset}>
                <option value="auto">Auto (Équilibré)</option>
                <option value="ultrafast">Ultra-rapide (Max vitesse CPU / GPU p1)</option>
                <option value="superfast">Super-rapide (p2)</option>
                <option value="veryfast">Très rapide (veryfast / p3)</option>
                <option value="faster">Rapide+ (faster / p4)</option>
                <option value="fast">Qualitatif rapide (fast / p5)</option>
                <option value="medium">Standard Qualité (medium)</option>
                <option value="slow">Compression maximale (slow · SVT-AV1/x264)</option>
              </select>
            </label>
          {/if}

          {#if effectiveVideoOp === 'compress'}
            <label class="field">
              <span>Niveau de compression</span>
              <select
                class="select"
                value={compressionLevel}
                onchange={(e) => {
                  const v = (e.target as HTMLSelectElement).value as 'light' | 'balanced' | 'strong' | 'custom';
                  compressionLevel = v;
                  if (v === 'light') crf = 21;
                  else if (v === 'balanced') crf = 26;
                  else if (v === 'strong') crf = 31;
                }}
              >
                <option value="light">Léger · Haute qualité (CRF 21)</option>
                <option value="balanced">Équilibré · Recommandé (CRF 26)</option>
                <option value="strong">Fort · Poids mini + audio 96k (CRF 31)</option>
                <option value="custom">Personnalisé (curseur CRF libre)</option>
              </select>
            </label>
            <label class="field">
              <span>Poids cible max (Mo, 0 = auto)</span>
              <input
                class="input tabular-nums"
                type="number"
                min="0"
                step="1"
                placeholder="Ex: 20"
                bind:value={targetSizeMb}
              />
            </label>
            <label class="field">
              <span>Résolution max</span>
              <select class="select" bind:value={compressHeight}>
                <option value={null}>Conserver l’origine</option>
                <option value={1080}>Max 1080p Full HD</option>
                <option value={720}>Max 720p HD</option>
                <option value={480}>Max 480p SD</option>
                <option value={360}>Max 360p Compact</option>
              </select>
            </label>
            <label class="field">
              <span>Qualité CRF ({crf} — 26 recommandé)</span>
              <input
                type="range"
                min="16"
                max="38"
                bind:value={crf}
                oninput={() => {
                  compressionLevel = 'custom';
                }}
              />
            </label>
          {/if}

          {#if effectiveVideoOp === 'edit'}
            <label class="field">
              <span>Recadrage ratio (Crop)</span>
              <select class="select" bind:value={cropAspect}>
                <option value="none">Original (sans recadrage)</option>
                <option value="16:9">16:9 Paysage (YouTube / TV)</option>
                <option value="9:16">9:16 Vertical (Shorts / Reels)</option>
                <option value="1:1">1:1 Carré (Instagram)</option>
                <option value="4:3">4:3 Classique</option>
              </select>
            </label>
            <label class="field">
              <span>Rotation</span>
              <select class="select" bind:value={vidRotateDeg}>
                <option value={0}>0° (Normal)</option>
                <option value={90}>90° Horaire</option>
                <option value={180}>180° Inversé</option>
                <option value={270}>270° Anti-horaire</option>
              </select>
            </label>
            <label class="field">
              <span>Vitesse de lecture ({playbackSpeed.toFixed(2)}×)</span>
              <input type="range" min="0.5" max="2.0" step="0.1" bind:value={playbackSpeed} />
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={vidFlipH} />
              <span>Miroir horizontal</span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={vidFlipV} />
              <span>Miroir vertical</span>
            </label>
          {/if}

          {#if effectiveVideoOp === 'trim' || effectiveVideoOp === 'merge'}
            <label class="check">
              <input type="checkbox" bind:checked={fastTrim} />
              <span>
                {effectiveVideoOp === 'merge'
                  ? 'Fusion rapide sans ré-encodage si compatible (-c copy)'
                  : 'Coupe instantanée sans ré-encodage (-c copy)'}
              </span>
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
        <div class="estimate-card" class:warn={estimate.warn || (sampleResult?.deltaPercent ?? 0) >= 0 && sampleResult !== null}>
          <div class="estimate-head">
            <span>Détail du rendu & prévision avant validation</span>
            <span class="tabular-nums">{estimate.headline}</span>
          </div>
          <div class="estimate-metrics">
            <span>{estimate.summary}</span>
          </div>
          {#if estimate.note}
            <p class="estimate-note">{estimate.note}</p>
          {/if}

          {#if 'beforeBytes' in estimate && 'afterBytes' in estimate && (estimate.beforeBytes ?? 0) > 0 && (estimate.afterBytes ?? 0) > 0}
            <SizeDeltaBanner
              beforeBytes={estimate.beforeBytes ?? 0}
              afterBytes={estimate.afterBytes ?? 0}
              label="Prévision avant lancement"
              isEstimate={true}
            />
          {/if}

          {#if !isAudioTool && (effectiveVideoOp === 'compress' || effectiveVideoOp === 'edit') && files.length > 0}
            <div class="preview-test-box">
              <div class="preview-test-row">
                <span class="preview-hint">
                  Mesurer sur un vrai extrait (3s) + aperçu visuel Avant / Après :
                </span>
                <button
                  type="button"
                  class="btn btn-secondary btn-xs"
                  disabled={busy || sampleLoading}
                  onclick={runSampleTest}
                >
                  <FlaskConical size={13} />
                  {sampleLoading ? 'Test en cours...' : 'Tester & prévisualiser (3s)'}
                </button>
              </div>

              {#if sampleResult}
                <SizeDeltaBanner
                  beforeBytes={sampleResult.sourceTotalBytes}
                  afterBytes={sampleResult.estimatedFinalBytes}
                  label="Projection totale après test réel (3s)"
                  subtitle="{sampleResult.encoderUsed}{sampleResult.targetWidth && sampleResult.targetHeight ? ` · ${sampleResult.targetWidth}×${sampleResult.targetHeight} px` : ''}"
                  isEstimate={true}
                />
                {#if sampleResult.warningMessage}
                  <p class="estimate-note warn">{sampleResult.warningMessage}</p>
                {/if}
                {#if sampleResult.beforeFrameDataUrl && sampleResult.afterFrameDataUrl}
                  <BeforeAfterSlider
                    beforeSrc={sampleResult.beforeFrameDataUrl}
                    afterSrc={sampleResult.afterFrameDataUrl}
                    beforeLabel="Avant (Original)"
                    afterLabel={effectiveVideoOp === 'edit' ? 'Après (Modifié)' : 'Après (Compressé)'}
                    beforeMeta={fmtBytes(sampleResult.sampleSourceBytes)}
                    afterMeta="{fmtBytes(sampleResult.sampleOutputBytes)} ({sampleResult.encoderUsed})"
                  />
                {/if}
              {/if}
            </div>
          {/if}
        </div>
      {/if}

      {#if canReplaceInPlace}
        <label class="replace-toggle" class:active={replaceOriginal}>
          <input type="checkbox" bind:checked={replaceOriginal} />
          <span>
            <strong>Remplacer le(s) fichier(s) d’origine directement</strong> (écriture sécurisée dans le même dossier puis suppression après validation)
          </span>
        </label>
        {#if replaceOriginal && !isAudioTool && effectiveVideoOp === 'compress'}
          <label class="check">
            <input type="checkbox" bind:checked={skipIfLarger} />
            <span>Sécurité anti-alourdissement : conserver l’original intact si le fichier généré est plus volumineux</span>
          </label>
        {/if}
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
        {#if lastBeforeBytes > 0 && lastAfterBytes > 0}
          <SizeDeltaBanner
            beforeBytes={lastBeforeBytes}
            afterBytes={lastAfterBytes}
            label="Bilan de taille (Avant → Après)"
          />
        {/if}
        <div class="result-banner" class:warn={resultIncreased}>
          {#if resultIncreased}
            <AlertTriangle size={16} />
          {:else}
            <CheckCircle2 size={16} />
          {/if}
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
                {@const pct = item.inputBytes > 0 ? Math.round(((item.outputBytes - item.inputBytes) / item.inputBytes) * 100) : 0}
                <span class="tabular-nums">
                  {fmtBytes(item.inputBytes)} → {fmtBytes(item.outputBytes)}
                  {#if pct !== 0}
                    <strong class:warn-txt={pct > 0}> ({pct > 0 ? `+${pct}%` : `${pct}%`})</strong>
                  {/if}
                </span>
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
  .opt-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(225px, 1fr));
    gap: 14px;
    align-items: end;
  }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--text-secondary); }
  .estimate-note {
    margin: 0;
    font-size: 11.5px;
    color: var(--text-muted);
    line-height: 1.45;
  }
  .estimate-note.warn {
    color: var(--warning);
    font-weight: 500;
  }
  .preview-hint {
    font-size: 12px;
    color: var(--text-secondary);
  }
  .warn-txt { color: var(--warning); }
  .check { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--text-primary); }
  .wb-actions { display: flex; justify-content: flex-end; gap: 10px; }
  .result-banner {
    display: flex; align-items: center; gap: 10px; padding: 12px 14px;
    border-radius: var(--radius-sm); background: var(--success-soft); color: var(--success); font-size: 13px;
  }
  .result-banner.warn {
    background: var(--warning-soft);
    border: 1px solid var(--warning);
    color: var(--warning);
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
