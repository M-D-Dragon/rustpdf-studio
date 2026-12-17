<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import { api, formatBackendError } from '$lib/services/tauri';
  import VisualOrderOrganizer, {
    type OrganizedMediaItem,
  } from '$lib/components/VisualOrderOrganizer.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import {
    ArrowLeft,
    CheckCircle2,
    FilePlus2,
    FileText,
    Film,
    FolderOpen,
    LayoutGrid,
    Music2,
    Play,
  } from 'lucide-svelte';

  type MergeTab = 'images_pdf' | 'images_merge' | 'pdf_merge' | 'video_merge' | 'audio_merge';

  let tool = $derived(appStore.activeToolDescriptor);
  let activeTab = $state<MergeTab>('images_pdf');
  let files = $state<string[]>([]);
  let items = $state<OrganizedMediaItem[]>([]);
  let outputFileName = $state('assemblage_1_a_10.pdf');
  let busy = $state(false);
  let resultText = $state<string | null>(null);
  let lastOutputPath = $state<string | null>(null);

  // Images -> PDF options
  let pageMode = $state<'a4' | 'letter' | 'fit'>('a4');
  let marginPt = $state(24);
  let replaceOriginal = $state(false);

  // Image Merge / Collage options
  let collageLayout = $state<'vertical' | 'horizontal' | 'grid'>('vertical');
  let collageCols = $state(3);
  let collageCellWidth = $state(640);
  let collageSpacing = $state(12);
  let collageFormat = $state('png');

  // Video / Audio options
  let videoOutFmt = $state('mp4');
  let fastCopy = $state(true);
  let audioOutFmt = $state('mp3');

  function defaultNameForTab(tab: MergeTab): string {
    switch (tab) {
      case 'images_pdf':
        return 'images_ordonnees.pdf';
      case 'images_merge':
        return collageLayout === 'vertical'
          ? `fusion_verticale.${collageFormat}`
          : collageLayout === 'horizontal'
            ? `fusion_horizontale.${collageFormat}`
            : `collage_grille.${collageFormat}`;
      case 'pdf_merge':
        return 'documents_fusionnes.pdf';
      case 'video_merge':
        return `video_fusionnee.${videoOutFmt}`;
      case 'audio_merge':
        return `audio_fusionne.${audioOutFmt}`;
    }
  }

  function switchTab(next: MergeTab) {
    if (activeTab === next) return;
    activeTab = next;
    files = [];
    items = [];
    resultText = null;
    lastOutputPath = null;
    outputFileName = defaultNameForTab(next);
  }

  let currentMode = $derived<'image' | 'pdf' | 'video' | 'audio'>(
    activeTab === 'pdf_merge'
      ? 'pdf'
      : activeTab === 'video_merge'
        ? 'video'
        : activeTab === 'audio_merge'
          ? 'audio'
          : 'image'
  );

  let currentExtensions = $derived.by(() => {
    switch (activeTab) {
      case 'images_pdf':
      case 'images_merge':
        return ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff'];
      case 'pdf_merge':
        return ['pdf'];
      case 'video_merge':
        return ['mp4', 'mkv', 'mov', 'webm', 'avi'];
      case 'audio_merge':
        return ['mp3', 'wav', 'flac', 'ogg', 'm4a', 'aac', 'opus'];
    }
  });

  function normalizedOutputName(fallbackExt: string): string {
    const clean = outputFileName.trim() || defaultNameForTab(activeTab);
    return clean.toLowerCase().endsWith(`.${fallbackExt.toLowerCase()}`)
      ? clean
      : `${clean}.${fallbackExt}`;
  }

  async function runFusion() {
    if (!files.length) {
      appStore.notify('warning', 'Ajoutez au moins un fichier à organiser');
      return;
    }
    busy = true;
    resultText = null;
    lastOutputPath = null;
    try {
      if (activeTab === 'images_pdf') {
        const useReplace = replaceOriginal && files.length === 1;
        let out: string | null = null;
        if (!useReplace) {
          out = await save({
            defaultPath: normalizedOutputName('pdf'),
            filters: [{ name: 'PDF', extensions: ['pdf'] }],
          });
          if (!out) return;
        }
        const configs = items.map((it) => ({
          rotateDeg: it.rotateDeg,
          label: it.label.trim() ? it.label.trim() : null,
        }));
        const res = await api.imagesToPdf(files, out, pageMode, marginPt, useReplace, configs);
        lastOutputPath = res.outputPath;
        resultText = `PDF de ${res.pageCount} page(s) créé dans l’ordre choisi → ${res.outputPath}`;
      } else if (activeTab === 'images_merge') {
        if (files.length < 2) {
          appStore.notify('warning', 'Sélectionnez au moins 2 images à fusionner');
          return;
        }
        const out = await save({
          defaultPath: normalizedOutputName(collageFormat),
          filters: [{ name: collageFormat.toUpperCase(), extensions: [collageFormat] }],
        });
        if (!out) return;
        const rots = items.map((it) => it.rotateDeg);
        const info = await api.imageCollage(
          files,
          out,
          collageCols,
          collageCellWidth,
          collageSpacing,
          [19, 22, 29],
          collageLayout,
          rots
        );
        lastOutputPath = info.outputPath;
        resultText = `Images fusionnées (${info.width}×${info.height} px) → ${info.outputPath}`;
      } else if (activeTab === 'pdf_merge') {
        if (files.length < 2) {
          appStore.notify('warning', 'Sélectionnez au moins 2 PDF à fusionner');
          return;
        }
        const out = await save({
          defaultPath: normalizedOutputName('pdf'),
          filters: [{ name: 'PDF', extensions: ['pdf'] }],
        });
        if (!out) return;
        const r = await api.pdfMerge(files, out);
        lastOutputPath = r.outputPath;
        resultText = `${r.pageCount} page(s) fusionnées → ${r.outputPath}`;
      } else if (activeTab === 'video_merge') {
        if (files.length < 2) {
          appStore.notify('warning', 'Sélectionnez au moins 2 vidéos à fusionner');
          return;
        }
        const out = await save({
          defaultPath: normalizedOutputName(videoOutFmt),
          filters: [{ name: videoOutFmt.toUpperCase(), extensions: [videoOutFmt] }],
        });
        if (!out) return;
        const path = await api.videoMerge(
          files,
          out,
          {
            operation: 'merge',
            outputFormat: videoOutFmt,
            fastTrim: fastCopy,
            hwMode: 'auto',
          },
          'merge.studio'
        );
        lastOutputPath = path;
        resultText = `${files.length} vidéo(s) fusionnée(s) → ${path}`;
      } else if (activeTab === 'audio_merge') {
        if (files.length < 2) {
          appStore.notify('warning', 'Sélectionnez au moins 2 pistes audio à fusionner');
          return;
        }
        const out = await save({
          defaultPath: normalizedOutputName(audioOutFmt),
          filters: [{ name: audioOutFmt.toUpperCase(), extensions: [audioOutFmt] }],
        });
        if (!out) return;
        const path = await api.audioProcess(
          files,
          out,
          { operation: 'merge', outputFormat: audioOutFmt },
          false,
          'merge.studio'
        );
        lastOutputPath = path;
        resultText = `${files.length} piste(s) fusionnée(s) → ${path}`;
      }

      if (resultText) {
        appStore.notify('success', 'Fusion terminée', resultText);
        await appStore.refreshDashboard();
      }
    } catch (err) {
      appStore.notify('error', 'Erreur lors de la fusion', formatBackendError(err));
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
      <span class="badge badge-ready">Organiseur 1→N + Aperçu</span>
    </div>

    <ToolGuideBanner toolId={tool.id} />

    <div class="panel tabs-card">
      <div class="merge-tabs">
        <button
          type="button"
          class="m-tab"
          class:active={activeTab === 'images_pdf'}
          onclick={() => switchTab('images_pdf')}
        >
          <FilePlus2 size={15} />
          <span>Images → PDF (1–10)</span>
        </button>
        <button
          type="button"
          class="m-tab"
          class:active={activeTab === 'images_merge'}
          onclick={() => switchTab('images_merge')}
        >
          <LayoutGrid size={15} />
          <span>Fusion Images</span>
        </button>
        <button
          type="button"
          class="m-tab"
          class:active={activeTab === 'pdf_merge'}
          onclick={() => switchTab('pdf_merge')}
        >
          <FileText size={15} />
          <span>Fusion PDF</span>
        </button>
        <button
          type="button"
          class="m-tab"
          class:active={activeTab === 'video_merge'}
          onclick={() => switchTab('video_merge')}
        >
          <Film size={15} />
          <span>Fusion Vidéo</span>
        </button>
        <button
          type="button"
          class="m-tab"
          class:active={activeTab === 'audio_merge'}
          onclick={() => switchTab('audio_merge')}
        >
          <Music2 size={15} />
          <span>Fusion Audio</span>
        </button>
      </div>
    </div>

    <div class="panel wb-card">
      <VisualOrderOrganizer
        mode={currentMode}
        bind:files
        bind:items
        extensions={currentExtensions}
        label={activeTab === 'images_pdf'
          ? 'Glissez vos images (ex: 1 à 10) pour les trier, nommer et prévisualiser en PDF'
          : activeTab === 'images_merge'
            ? 'Glissez vos images pour les assembler côte à côte ou verticalement'
            : activeTab === 'pdf_merge'
              ? 'Glissez vos PDF pour prévisualiser la Page 1 et définir l’ordre exact'
              : activeTab === 'video_merge'
                ? 'Glissez vos vidéos pour définir l’ordre d’enchaînement'
                : 'Glissez vos pistes audio à assembler'}
        pageMode={activeTab === 'images_merge' ? 'collage' : pageMode}
        {marginPt}
        {collageLayout}
        collageColumns={collageCols}
        {collageSpacing}
        allowLabelEdit={activeTab === 'images_pdf' || activeTab === 'pdf_merge'}
        allowRotate={activeTab === 'images_pdf' || activeTab === 'images_merge'}
      />

      <div class="opt-grid">
        <label class="field">
          <span>Nom du fichier de sortie</span>
          <input
            class="input"
            type="text"
            placeholder={defaultNameForTab(activeTab)}
            bind:value={outputFileName}
          />
        </label>

        {#if activeTab === 'images_pdf'}
          <label class="field">
            <span>Format de page PDF</span>
            <select class="select" bind:value={pageMode}>
              <option value="a4">A4 centré (recommandé)</option>
              <option value="letter">US Letter centré</option>
              <option value="fit">Ajusté à chaque image</option>
            </select>
          </label>
          <label class="field">
            <span>Marges (points pt)</span>
            <input class="input tabular-nums" type="number" min="0" max="100" bind:value={marginPt} />
          </label>
        {:else if activeTab === 'images_merge'}
          <label class="field">
            <span>Disposition de fusion</span>
            <select class="select" bind:value={collageLayout}>
              <option value="vertical">Verticale (1 colonne empilée)</option>
              <option value="horizontal">Horizontale (côte à côte)</option>
              <option value="grid">Grille / Mosaïque</option>
            </select>
          </label>
          {#if collageLayout === 'grid'}
            <label class="field">
              <span>Colonnes</span>
              <input class="input tabular-nums" type="number" min="1" max="10" bind:value={collageCols} />
            </label>
          {/if}
          <label class="field">
            <span>Largeur par image (px)</span>
            <input class="input tabular-nums" type="number" min="120" max="1600" bind:value={collageCellWidth} />
          </label>
          <label class="field">
            <span>Espacement (px)</span>
            <input class="input tabular-nums" type="number" min="0" max="100" bind:value={collageSpacing} />
          </label>
          <label class="field">
            <span>Format de sortie</span>
            <select class="select" bind:value={collageFormat}>
              <option value="png">PNG (sans perte)</option>
              <option value="jpg">JPEG</option>
              <option value="webp">WebP</option>
            </select>
          </label>
        {:else if activeTab === 'video_merge'}
          <label class="field">
            <span>Format vidéo</span>
            <select class="select" bind:value={videoOutFmt}>
              <option value="mp4">MP4</option>
              <option value="mkv">MKV</option>
              <option value="mov">MOV</option>
            </select>
          </label>
          <label class="check">
            <input type="checkbox" bind:checked={fastCopy} />
            <span>Fusion instantanée sans ré-encodage (codecs identiques)</span>
          </label>
        {:else if activeTab === 'audio_merge'}
          <label class="field">
            <span>Format audio</span>
            <select class="select" bind:value={audioOutFmt}>
              <option value="mp3">MP3</option>
              <option value="wav">WAV</option>
              <option value="flac">FLAC</option>
              <option value="m4a">M4A</option>
            </select>
          </label>
        {/if}
      </div>

      {#if activeTab === 'images_pdf' && files.length === 1}
        <label class="replace-toggle" class:active={replaceOriginal}>
          <input type="checkbox" bind:checked={replaceOriginal} />
          <span>
            <strong>Remplacer l'image d'origine directement</strong> (crée le PDF et supprime l'image source après validation)
          </span>
        </label>
      {/if}

      <ActiveJobProgress
        toolId={activeTab === 'images_pdf'
          ? 'pdf.from_images'
          : activeTab === 'images_merge'
            ? 'image.collage'
            : activeTab === 'pdf_merge'
              ? 'pdf.merge'
              : activeTab === 'video_merge'
                ? 'video.merge'
                : 'audio.merge'}
      />

      <div class="wb-actions">
        <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
          Annuler
        </button>
        <button type="button" class="btn btn-primary" disabled={busy || !files.length} onclick={runFusion}>
          <Play size={15} /> {busy ? 'Assemblage en cours...' : activeTab === 'images_pdf' ? 'Créer le PDF ordonné' : 'Fusionner & Enregistrer'}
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
    max-width: 1080px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .wb-head { display: flex; align-items: center; justify-content: space-between; gap: 14px; flex-wrap: wrap; }
  .wb-title { display: flex; align-items: center; gap: 12px; flex: 1; }
  .wb-title h1 { font-size: 20px; }
  .wb-title p { margin: 2px 0 0; font-size: 13px; color: var(--text-secondary); }
  .wb-ico {
    width: 40px; height: 40px; display: grid; place-items: center;
    border-radius: var(--radius-sm); background: var(--accent-soft); color: var(--accent);
  }
  .tabs-card { padding: 12px; }
  .merge-tabs {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: 8px;
  }
  .m-tab {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.18s ease-out;
  }
  .m-tab:hover { border-color: var(--accent); color: var(--text-primary); }
  .m-tab.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
  }
  .wb-card { padding: 20px; display: flex; flex-direction: column; gap: 16px; }
  .opt-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 14px;
    align-items: end;
  }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--text-secondary); }
  .wb-actions { display: flex; justify-content: flex-end; gap: 10px; }
  .result-banner {
    display: flex; align-items: center; gap: 10px; padding: 12px 14px;
    border-radius: var(--radius-sm); background: var(--success-soft); color: var(--success); font-size: 13px;
  }
</style>
