<script lang="ts">
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import { api, formatBackendError, type MediaInfo } from '$lib/services/tauri';
  import FilePickerList from '$lib/components/FilePickerList.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import { ArrowLeft, Play, CheckCircle2, Info, FolderOpen } from 'lucide-svelte';

  let tool = $derived(appStore.activeToolDescriptor);
  let files = $state<string[]>([]);
  let busy = $state(false);
  let resultText = $state<string | null>(null);
  let lastOutputPath = $state<string | null>(null);
  let mediaInfo = $state<MediaInfo | null>(null);
  let replaceOriginal = $state(false);

  // Audio opts
  let audioOp = $state('convert');
  let audioFormat = $state('mp3');
  let bitrate = $state(192);
  let startSec = $state(0);
  let durationSec = $state(0);
  let volumeFactor = $state(1.0);

  // Video opts
  let videoOp = $state('convert');
  let videoFormat = $state('mp4');
  let crf = $state(26);
  let speedPreset = $state('auto');
  let targetHeight = $state(720);
  let fps = $state(12);

  function fmtBytes(b: number): string {
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} Ko`;
    if (b < 1024 * 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1)} Mo`;
    return `${(b / (1024 * 1024 * 1024)).toFixed(2)} Go`;
  }

  let canReplaceInPlace = $derived(
    tool?.id === 'media.audio'
      ? audioOp !== 'merge'
      : videoOp !== 'frames'
  );

  let estimate = $derived.by(() => {
    if (!mediaInfo || !tool) return null;
    const totalDur = mediaInfo.durationSec || 0;
    const effDur =
      durationSec > 0
        ? Math.min(durationSec, Math.max(0, totalDur - startSec))
        : Math.max(0, totalDur - startSec);
    const ratioDur = totalDur > 0 ? effDur / totalDur : 1;
    const baseBytes = mediaInfo.fileSize * ratioDur;

    if (tool.id === 'media.audio') {
      const est =
        audioFormat === 'wav'
          ? effDur * 44100 * 2 * 2
          : (effDur * bitrate * 1000) / 8;
      return {
        summary: `${effDur.toFixed(1)}s · ${audioFormat.toUpperCase()} à ${bitrate} kbps`,
        minBytes: est * 0.85,
        maxBytes: est * 1.15,
      };
    }

    const vStream = mediaInfo.streams.find((s) => s.codecType === 'video');
    const srcW = vStream?.width ?? 1920;
    const srcH = vStream?.height ?? 1080;

    if (videoOp === 'frames') {
      const count = Math.max(1, Math.ceil(effDur * fps));
      return {
        summary: `~${count} images PNG (${srcW}×${srcH} px à ${fps} FPS)`,
        minBytes: count * 120_000,
        maxBytes: count * 650_000,
      };
    }
    if (videoOp === 'extract_audio') {
      const est = (effDur * 192 * 1000) / 8;
      return {
        summary: `Piste audio MP3 (${effDur.toFixed(1)}s, 192 kbps)`,
        minBytes: est * 0.85,
        maxBytes: est * 1.15,
      };
    }
    if (videoOp === 'gif') {
      const estW = Math.round((srcW * targetHeight) / Math.max(1, srcH));
      const frames = Math.max(1, Math.ceil(effDur * fps));
      const est = frames * estW * targetHeight * 0.16;
      return {
        summary: `GIF ${estW}×${targetHeight} px · ${fps} FPS (~${frames} frames)`,
        minBytes: est * 0.55,
        maxBytes: est * 1.45,
      };
    }
    if (videoOp === 'compress') {
      // Lower CRF = higher quality/size; CRF 24 typically compresses heavily relative to high-bitrate sources
      const factor = Math.pow(0.84, crf - 18);
      const est = Math.max(baseBytes * 0.08, baseBytes * factor);
      return {
        summary: `H.264 CRF ${crf} · ${srcW}×${srcH} px · ${effDur.toFixed(1)}s`,
        minBytes: est * 0.6,
        maxBytes: Math.min(baseBytes, est * 1.45),
      };
    }
    if (videoOp === 'resize') {
      const estW = Math.round((srcW * targetHeight) / Math.max(1, srcH));
      const scaleArea = (targetHeight * targetHeight) / Math.max(1, srcH * srcH);
      const est = baseBytes * Math.min(1, Math.max(0.18, scaleArea));
      return {
        summary: `Résolution ${estW}×${targetHeight} px · ${effDur.toFixed(1)}s`,
        minBytes: est * 0.65,
        maxBytes: est * 1.35,
      };
    }
    return {
      summary: `${videoFormat.toUpperCase()} · ${srcW}×${srcH} px · ${effDur.toFixed(1)}s`,
      minBytes: baseBytes * 0.75,
      maxBytes: baseBytes * 1.15,
    };
  });

  async function onFilesChanged(next: string[]) {
    resultText = null;
    lastOutputPath = null;
    mediaInfo = null;
    if (!next.length) return;
    try {
      mediaInfo = await api.mediaProbe(next[0]);
    } catch (err) {
      appStore.notify('warning', 'Inspection FFprobe impossible', formatBackendError(err));
    }
  }

  async function run() {
    if (!tool || files.length === 0) {
      appStore.notify('warning', 'Sélectionnez un fichier média');
      return;
    }
    busy = true;
    resultText = null;
    lastOutputPath = null;
    const useReplace = replaceOriginal && canReplaceInPlace;
    try {
      if (tool.id === 'media.audio') {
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
            operation: audioOp,
            outputFormat: audioFormat,
            bitrateKbps: bitrate,
            startSec: startSec > 0 ? startSec : null,
            durationSec: durationSec > 0 ? durationSec : null,
            volumeFactor: audioOp === 'volume' ? volumeFactor : null,
          },
          useReplace
        );
        lastOutputPath = res;
        resultText = useReplace
          ? `Fichier remplacé directement → ${res}`
          : `Piste exportée → ${res}`;
      } else {
        if (videoOp === 'frames') {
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
            false
          );
          lastOutputPath = list[0] ?? dir;
          resultText = `${list.length} frame(s) PNG extraite(s) dans ${dir}`;
        } else {
          const ext = videoOp === 'gif' ? 'gif' : videoOp === 'extract_audio' ? 'mp3' : videoFormat;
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
              operation: videoOp,
              outputFormat: ext,
              crf,
              speedPreset,
              startSec: startSec > 0 ? startSec : null,
              durationSec: durationSec > 0 ? durationSec : null,
              targetHeight,
              fps,
            },
            useReplace
          );
          lastOutputPath = list[0];
          const prevSize = mediaInfo?.fileSize ?? 0;
          try {
            const nextInfo = await api.mediaProbe(list[0]);
            if (useReplace) {
              files = [list[0]];
              mediaInfo = nextInfo;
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
        appStore.notify('success', 'Traitement média terminé', resultText);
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
      <span class="badge {tool.availability === 'ready' ? 'badge-ready' : 'badge-missing'}">
        {tool.availability === 'ready' ? 'FFmpeg prêt · Taille illimitée' : 'FFmpeg requis'}
      </span>
    </div>

    <ToolGuideBanner toolId={tool.id} />

    <div class="panel wb-card">
      <FilePickerList
        bind:files
        multiple={tool.id === 'media.audio' && audioOp === 'merge'}
        extensions={tool.id === 'media.audio'
          ? ['mp3', 'wav', 'flac', 'aac', 'ogg', 'opus', 'm4a', 'mp4', 'mkv', 'mov']
          : ['mp4', 'mkv', 'mov', 'webm', 'avi', 'm4v']}
        label={tool.id === 'media.audio' ? 'Sélectionner audio ou vidéo source (sans limite de taille)' : 'Sélectionner une vidéo (sans limite de taille)'}
        onchanged={onFilesChanged}
      />

      {#if mediaInfo}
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

      {#if tool.id === 'media.audio'}
        <div class="opt-grid">
          <label class="field">
            <span>Opération</span>
            <select class="select" bind:value={audioOp}>
              <option value="convert">Convertir le format</option>
              <option value="trim">Découper (plage temporelle)</option>
              <option value="merge">Fusionner plusieurs pistes</option>
              <option value="extract">Extraire l’audio d’une vidéo</option>
              <option value="volume">Régler le volume</option>
              <option value="normalize">Normaliser (EBU R128 loudnorm)</option>
            </select>
          </label>
          <label class="field">
            <span>Format de sortie</span>
            <select class="select" bind:value={audioFormat}>
              <option value="mp3">MP3</option>
              <option value="wav">WAV</option>
              <option value="flac">FLAC</option>
              <option value="aac">AAC (m4a)</option>
              <option value="ogg">OGG Vorbis</option>
              <option value="opus">Opus</option>
            </select>
          </label>
          <label class="field">
            <span>Bitrate (kbps)</span>
            <input class="input tabular-nums" type="number" min="32" max="512" bind:value={bitrate} />
          </label>
          {#if audioOp === 'volume'}
            <label class="field">
              <span>Facteur de volume ({volumeFactor}x)</span>
              <input type="range" min="0.2" max="3.0" step="0.1" bind:value={volumeFactor} />
            </label>
          {/if}
          {#if audioOp === 'trim'}
            <label class="field"><span>Début (secondes)</span><input class="input tabular-nums" type="number" min="0" step="0.5" bind:value={startSec} /></label>
            <label class="field"><span>Durée (secondes, 0 = fin)</span><input class="input tabular-nums" type="number" min="0" step="0.5" bind:value={durationSec} /></label>
          {/if}
        </div>
      {:else}
        <div class="opt-grid">
          <label class="field">
            <span>Opération vidéo</span>
            <select class="select" bind:value={videoOp}>
              <option value="convert">Convertir le conteneur</option>
              <option value="compress">Compresser (H.264 CRF)</option>
              <option value="trim">Découper (plage temporelle)</option>
              <option value="gif">Créer un GIF (palette 2 passes)</option>
              <option value="frames">Extraire des frames (PNG)</option>
              <option value="extract_audio">Extraire la piste audio (MP3)</option>
              <option value="resize">Réduire la résolution</option>
            </select>
          </label>
          {#if videoOp === 'convert' || videoOp === 'compress' || videoOp === 'resize' || videoOp === 'trim'}
            <label class="field">
              <span>Format sortie</span>
              <select class="select" bind:value={videoFormat}>
                <option value="mp4">MP4</option>
                <option value="webm">WebM</option>
                <option value="mkv">MKV</option>
                <option value="mov">MOV</option>
              </select>
            </label>
          {/if}
          {#if videoOp === 'compress'}
            <label class="field">
              <span>Vitesse d’encodage</span>
              <select class="select" bind:value={speedPreset}>
                <option value="auto">Auto (GPU matériel si dispo / veryfast)</option>
                <option value="ultrafast">Ultra-rapide (CPU ultrafast)</option>
                <option value="balanced">Qualité équilibrée (CPU fast)</option>
              </select>
            </label>
            <label class="field">
              <span>Qualité CRF ({crf} — plus bas = meilleur, 26 recommandé)</span>
              <input type="range" min="16" max="38" bind:value={crf} />
            </label>
          {/if}
          {#if videoOp === 'resize' || videoOp === 'gif'}
            <label class="field">
              <span>Hauteur cible (px)</span>
              <select class="select" bind:value={targetHeight}>
                <option value={1080}>1080p</option>
                <option value={720}>720p</option>
                <option value={480}>480p</option>
                <option value={360}>360p</option>
              </select>
            </label>
          {/if}
          {#if videoOp === 'frames' || videoOp === 'gif'}
            <label class="field">
              <span>Images / seconde (FPS)</span>
              <input class="input tabular-nums" type="number" min="1" max="30" bind:value={fps} />
            </label>
          {/if}
          {#if videoOp === 'trim' || videoOp === 'gif'}
            <label class="field"><span>Début (s)</span><input class="input tabular-nums" type="number" min="0" step="0.5" bind:value={startSec} /></label>
            <label class="field"><span>Durée (s, 0 = fin)</span><input class="input tabular-nums" type="number" min="0" step="0.5" bind:value={durationSec} /></label>
          {/if}
        </div>
      {/if}

      {#if estimate && mediaInfo}
        <div class="estimate-card">
          <div class="estimate-head">
            <span>Aperçu estimé avant validation</span>
            <span class="tabular-nums">
              {fmtBytes(mediaInfo.fileSize)} → ~{fmtBytes(estimate.minBytes)} – {fmtBytes(estimate.maxBytes)}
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
            <strong>Remplacer le fichier d’origine directement</strong> (supprime l’ancien fichier uniquement après validation complète)
          </span>
        </label>
      {/if}

      <ActiveJobProgress toolId={tool.id} />

      <div class="wb-actions">
        <button type="button" class="btn btn-primary" disabled={busy || !files.length} onclick={run}>
          <Play size={15} /> {busy ? 'Traitement FFmpeg...' : 'Valider et exécuter'}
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
  .probe-box {
    display: flex; align-items: center; gap: 10px; padding: 10px 12px;
    border-radius: var(--radius-sm); background: var(--bg-elevated); font-size: 12.5px;
  }
  .probe-text { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .stream-pill {
    padding: 2px 7px; border-radius: 4px; background: var(--bg-input); font-size: 11px; color: var(--text-secondary);
  }
  .opt-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 12px; }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--text-secondary); }
  .wb-actions { display: flex; justify-content: flex-end; }
  .result-banner {
    display: flex; align-items: center; gap: 10px; padding: 12px 14px;
    border-radius: var(--radius-sm); background: var(--success-soft); color: var(--success); font-size: 13px;
  }
</style>
