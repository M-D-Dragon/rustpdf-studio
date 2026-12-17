<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import { api, formatBackendError, type ImageComparePreview, type ImageEstimate } from '$lib/services/tauri';
  import FilePickerList from '$lib/components/FilePickerList.svelte';
  import VisualOrderOrganizer, {
    type OrganizedMediaItem,
  } from '$lib/components/VisualOrderOrganizer.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import BeforeAfterSlider from '$lib/components/BeforeAfterSlider.svelte';
  import SizeDeltaBanner from '$lib/components/SizeDeltaBanner.svelte';
  import PresetChips, { type PresetOption } from '$lib/components/PresetChips.svelte';
  import { ArrowLeft, Play, CheckCircle2, FolderOpen, Eye } from 'lucide-svelte';

  let tool = $derived(appStore.activeToolDescriptor);
  let files = $state<string[]>([]);
  let busy = $state(false);
  let resultText = $state<string | null>(null);
  let lastOutputPath = $state<string | null>(null);
  let ocrResult = $state<string | null>(null);
  let replaceOriginal = $state(false);
  let estimate = $state<ImageEstimate | null>(null);
  let comparePreview = $state<ImageComparePreview | null>(null);
  let previewLoading = $state(false);
  let lastBeforeBytes = $state(0);
  let lastAfterBytes = $state(0);

  // Transform state
  let outputFormat = $state('webp');
  let quality = $state(86);
  let resizeWidth = $state<number | null>(null);
  let resizeHeight = $state<number | null>(null);
  let keepAspect = $state(true);
  let rotateDeg = $state(0);
  let flipH = $state(false);
  let flipV = $state(false);
  let filter = $state('none');
  let brightness = $state(0);
  let contrast = $state(0);
  let saturation = $state(0);
  let sharpen = $state(0);

  // Collage state
  let collageItems = $state<OrganizedMediaItem[]>([]);
  let collageLayout = $state<'grid' | 'vertical' | 'horizontal'>('grid');
  let collageOutputName = $state('collage.png');
  let columns = $state(3);
  let cellWidth = $state(420);
  let spacingPx = $state(16);

  // OCR & BG Removal
  let ocrLang = $state('fra+eng');
  let bgTolerance = $state(38);
  let activeImagePreset = $state('webp_balanced');

  const imageCompressPresets: PresetOption[] = [
    { id: 'webp_fast', label: 'WebP Ultra-Léger (72%)', hint: 'Division du poids max · Web' },
    { id: 'webp_balanced', label: 'WebP Équilibré (85%)', hint: 'Netteté/poids optimal' },
    { id: 'jpg_web', label: 'JPEG Universel (82%)', hint: 'Compatible partout' },
    { id: 'webp_hq', label: 'Archive HD (WebP 94%)', hint: 'Détails fins préservés' },
    { id: 'png_lossless', label: 'PNG Sans perte', hint: 'Zéro dégradation · Transparence' },
  ];

  function applyImagePreset(id: string) {
    activeImagePreset = id;
    if (id === 'webp_fast') {
      outputFormat = 'webp';
      quality = 72;
    } else if (id === 'webp_balanced') {
      outputFormat = 'webp';
      quality = 85;
    } else if (id === 'jpg_web') {
      outputFormat = 'jpg';
      quality = 82;
    } else if (id === 'webp_hq') {
      outputFormat = 'webp';
      quality = 94;
    } else if (id === 'png_lossless') {
      outputFormat = 'png';
      quality = 100;
    }
  }

  let isTransformTool = $derived(
    tool
      ? ['image.convert', 'image.resize', 'image.filters', 'image.transform'].includes(tool.id)
      : false
  );

  let canReplaceInPlace = $derived(
    tool ? isTransformTool || tool.id === 'image.remove_bg' : false
  );

  function fmtBytes(b: number): string {
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} Ko`;
    return `${(b / (1024 * 1024)).toFixed(1)} Mo`;
  }

  $effect(() => {
    void tool?.id;
    files = [];
    collageItems = [];
    resultText = null;
    lastOutputPath = null;
    ocrResult = null;
    estimate = null;
    comparePreview = null;
    lastBeforeBytes = 0;
    lastAfterBytes = 0;
  });

  $effect(() => {
    void [
      files[0],
      outputFormat,
      quality,
      resizeWidth,
      resizeHeight,
      keepAspect,
      rotateDeg,
      flipH,
      flipV,
      filter,
      brightness,
      contrast,
      saturation,
      sharpen,
    ];
    comparePreview = null;
  });

  $effect(() => {
    const src = files[0];
    const id = tool?.id;
    if (!src || !id || id === 'image.collage' || id === 'image.ocr') {
      estimate = null;
      return;
    }
    const fmt = id === 'image.remove_bg' ? 'png' : outputFormat;
    const q = id === 'image.remove_bg' ? 90 : quality;
    const rw = id === 'image.resize' || id === 'image.transform' ? (resizeWidth || null) : null;
    const rh = id === 'image.resize' || id === 'image.transform' ? (resizeHeight || null) : null;
    const ka = id === 'image.resize' || id === 'image.transform' ? keepAspect : true;
    const rot = id === 'image.resize' || id === 'image.transform' ? rotateDeg : 0;

    let cancelled = false;
    api
      .imageEstimate(src, fmt, q, rw, rh, ka, rot)
      .then((res) => {
        if (!cancelled) estimate = res;
      })
      .catch(() => {
        if (!cancelled) estimate = null;
      });
    return () => {
      cancelled = true;
    };
  });

  async function runComparePreview() {
    if (!files[0] || !isTransformTool) return;
    previewLoading = true;
    comparePreview = null;
    try {
      comparePreview = await api.imagePreviewCompare(files[0], {
        outputFormat,
        quality,
        resizeWidth: resizeWidth || null,
        resizeHeight: resizeHeight || null,
        keepAspect,
        crop: null,
        rotateDeg,
        flipHorizontal: flipH,
        flipVertical: flipV,
        filter,
        brightness,
        contrast,
        saturation,
        sharpen,
      });
    } catch (err) {
      appStore.notify('error', 'Aperçu impossible', formatBackendError(err));
    } finally {
      previewLoading = false;
    }
  }

  async function run() {
    if (!tool || files.length === 0) {
      appStore.notify('warning', 'Sélectionnez au moins une image');
      return;
    }
    busy = true;
    resultText = null;
    lastOutputPath = null;
    ocrResult = null;
    lastBeforeBytes = 0;
    lastAfterBytes = 0;
    const useReplace = replaceOriginal && canReplaceInPlace;
    try {
      if (tool.id === 'image.ocr') {
        ocrResult = await api.imageOcr(files[0], ocrLang);
        appStore.notify('success', 'Texte extrait via Tesseract');
        return;
      }
      if (isTransformTool) {
        let out: string | null = null;
        if (!useReplace) {
          out = await save({
            defaultPath: `image_traitee.${outputFormat}`,
            filters: [{ name: outputFormat.toUpperCase(), extensions: [outputFormat] }],
          });
          if (!out) return;
        }
        const info = await api.imageProcess(
          files[0],
          out,
          {
            outputFormat,
            quality,
            resizeWidth: resizeWidth || null,
            resizeHeight: resizeHeight || null,
            keepAspect,
            crop: null,
            rotateDeg,
            flipHorizontal: flipH,
            flipVertical: flipV,
            filter,
            brightness,
            contrast,
            saturation,
            sharpen,
          },
          useReplace
        );
        lastOutputPath = info.outputPath;
        lastBeforeBytes = estimate?.inputBytes ?? 0;
        lastAfterBytes = info.outputBytes;
        resultText = useReplace
          ? `Image remplacée directement (${info.width}×${info.height} px, ${fmtBytes(info.outputBytes)}) → ${info.outputPath}`
          : `${info.width}×${info.height} px (${fmtBytes(info.outputBytes)}) → ${info.outputPath}`;
      } else if (tool.id === 'image.collage') {
        const defName = collageOutputName.trim() || 'collage.png';
        const out = await save({
          defaultPath: defName,
          filters: [{ name: 'Image', extensions: ['png', 'jpg', 'webp'] }],
        });
        if (!out) return;
        const rots = collageItems.map((it) => it.rotateDeg);
        const info = await api.imageCollage(
          files,
          out,
          columns,
          cellWidth,
          spacingPx,
          [19, 22, 29],
          collageLayout,
          rots
        );
        lastOutputPath = info.outputPath;
        resultText = `Fusion / Collage ${info.width}×${info.height} px → ${info.outputPath}`;
      } else if (tool.id === 'image.remove_bg') {
        let out: string | null = null;
        if (!useReplace) {
          out = await save({
            defaultPath: 'detourage.png',
            filters: [{ name: 'PNG Transparent', extensions: ['png'] }],
          });
          if (!out) return;
        }
        const info = await api.imageRemoveBg(files[0], out, bgTolerance, useReplace);
        lastOutputPath = info.outputPath;
        lastBeforeBytes = estimate?.inputBytes ?? 0;
        lastAfterBytes = info.outputBytes;
        resultText = useReplace
          ? `Image détourée et remplacée (PNG RGBA ${info.width}×${info.height}) → ${info.outputPath}`
          : `Arrière-plan supprimé (PNG RGBA ${info.width}×${info.height}) → ${info.outputPath}`;
      }
      if (resultText) {
        appStore.notify('success', 'Traitement image terminé', resultText);
        await appStore.refreshDashboard();
      }
    } catch (err) {
      appStore.notify('error', 'Erreur image', formatBackendError(err));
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
        {tool.availability === 'ready' ? 'Natif Rust' : 'Tesseract requis'}
      </span>
    </div>

    <ToolGuideBanner toolId={tool.id} />

    <div class="panel wb-card">
      {#if tool.id === 'image.collage'}
        <VisualOrderOrganizer
          mode="image"
          bind:files
          bind:items={collageItems}
          extensions={['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff']}
          label="Glissez vos images (1–10+) pour les ordonner et prévisualiser l’assemblage"
          pageMode="collage"
          {collageLayout}
          collageColumns={columns}
          collageSpacing={spacingPx}
          allowLabelEdit={false}
          allowRotate={true}
        />
      {:else}
        <FilePickerList
          bind:files
          multiple={false}
          extensions={['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff']}
          label="Glissez votre image"
        />
      {/if}

      {#if tool.id === 'image.convert' || tool.id === 'image.transform'}
        <PresetChips
          title="Modes prédéfinis de compression Image"
          items={imageCompressPresets}
          activeId={activeImagePreset}
          onselect={applyImagePreset}
        />
        <div class="opt-grid">
          <label class="field">
            <span>Format de sortie</span>
            <select class="select" bind:value={outputFormat}>
              <option value="webp">WebP</option>
              <option value="png">PNG</option>
              <option value="jpg">JPEG</option>
              <option value="bmp">BMP</option>
              <option value="tiff">TIFF</option>
            </select>
          </label>
          <label class="field">
            <span>Qualité compression ({quality}%)</span>
            <input type="range" min="10" max="100" bind:value={quality} />
          </label>
        </div>
      {/if}

      {#if tool.id === 'image.resize' || tool.id === 'image.transform'}
        <div class="opt-grid">
          {#if tool.id === 'image.resize'}
            <label class="field">
              <span>Format sortie</span>
              <select class="select" bind:value={outputFormat}>
                <option value="webp">WebP</option>
                <option value="png">PNG</option>
                <option value="jpg">JPEG</option>
              </select>
            </label>
          {/if}
          <label class="field">
            <span>Largeur cible (px, vide = auto)</span>
            <input class="input tabular-nums" type="number" min="1" bind:value={resizeWidth} />
          </label>
          <label class="field">
            <span>Hauteur cible (px, vide = auto)</span>
            <input class="input tabular-nums" type="number" min="1" bind:value={resizeHeight} />
          </label>
          <label class="field">
            <span>Rotation</span>
            <select class="select" bind:value={rotateDeg}>
              <option value={0}>0°</option>
              <option value={90}>90°</option>
              <option value={180}>180°</option>
              <option value={270}>270°</option>
            </select>
          </label>
        </div>
        <div class="checks-row">
          <label class="check"><input type="checkbox" bind:checked={keepAspect} /> Conserver le ratio</label>
          <label class="check"><input type="checkbox" bind:checked={flipH} /> Miroir horizontal</label>
          <label class="check"><input type="checkbox" bind:checked={flipV} /> Miroir vertical</label>
        </div>
      {/if}

      {#if tool.id === 'image.filters' || tool.id === 'image.transform'}
        <div class="opt-grid">
          {#if tool.id === 'image.filters'}
            <label class="field">
              <span>Format sortie</span>
              <select class="select" bind:value={outputFormat}>
                <option value="webp">WebP</option>
                <option value="png">PNG</option>
                <option value="jpg">JPEG</option>
              </select>
            </label>
          {/if}
          <label class="field">
            <span>Filtre</span>
            <select class="select" bind:value={filter}>
              <option value="none">Aucun</option>
              <option value="grayscale">Niveaux de gris</option>
              <option value="sepia">Sépia</option>
              <option value="invert">Négatif</option>
              <option value="blur">Flou doux</option>
            </select>
          </label>
          <label class="field"><span>Luminosité ({brightness})</span><input type="range" min="-80" max="80" bind:value={brightness} /></label>
          <label class="field"><span>Contraste ({contrast})</span><input type="range" min="-80" max="80" bind:value={contrast} /></label>
          <label class="field"><span>Saturation ({saturation})</span><input type="range" min="-100" max="100" bind:value={saturation} /></label>
          <label class="field"><span>Netteté ({sharpen})</span><input type="range" min="0" max="10" step="0.5" bind:value={sharpen} /></label>
        </div>
      {/if}

      {#if tool.id === 'image.collage'}
        <div class="opt-grid">
          <label class="field">
            <span>Nom du fichier fusionné</span>
            <input class="input" type="text" placeholder="collage.png" bind:value={collageOutputName} />
          </label>
          <label class="field">
            <span>Disposition de fusion</span>
            <select class="select" bind:value={collageLayout}>
              <option value="grid">Grille / Mosaïque</option>
              <option value="vertical">Fusion verticale (empilée)</option>
              <option value="horizontal">Fusion horizontale (côte à côte)</option>
            </select>
          </label>
          {#if collageLayout === 'grid'}
            <label class="field"><span>Colonnes</span><input class="input tabular-nums" type="number" min="1" max="10" bind:value={columns} /></label>
          {/if}
          <label class="field"><span>Largeur cellule (px)</span><input class="input tabular-nums" type="number" min="100" max="1600" bind:value={cellWidth} /></label>
          <label class="field"><span>Espacement (px)</span><input class="input tabular-nums" type="number" min="0" max="100" bind:value={spacingPx} /></label>
        </div>
      {:else if tool.id === 'image.remove_bg'}
        <div class="opt-grid">
          <label class="field">
            <span>Tolérance détourage fond uni ({bgTolerance})</span>
            <input type="range" min="8" max="140" bind:value={bgTolerance} />
          </label>
        </div>
      {:else if tool.id === 'image.ocr'}
        <div class="opt-grid">
          <label class="field">
            <span>Langues Tesseract (ex: fra+eng)</span>
            <input class="input font-mono" type="text" bind:value={ocrLang} />
          </label>
        </div>
      {/if}

      {#if estimate}
        <div class="estimate-card">
          <div class="estimate-head">
            <span>Aperçu estimé avant validation</span>
            <span class="tabular-nums">
              {fmtBytes(estimate.inputBytes)} → ~{fmtBytes(estimate.estimatedMinBytes)} – {fmtBytes(estimate.estimatedMaxBytes)}
            </span>
          </div>
          <div class="estimate-metrics">
            <span>
              {estimate.sourceWidth}×{estimate.sourceHeight} px → {estimate.targetWidth}×{estimate.targetHeight} px
              · {tool.id === 'image.remove_bg' ? 'PNG RGBA' : outputFormat.toUpperCase()}
            </span>
          </div>
          <SizeDeltaBanner
            beforeBytes={estimate.inputBytes}
            afterBytes={Math.round((estimate.estimatedMinBytes + estimate.estimatedMaxBytes) / 2)}
            label="Estimation de gain avant validation"
            isEstimate={true}
          />
          {#if isTransformTool}
            <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;margin-top:6px;flex-wrap:wrap;">
              <span style="font-size:12px;color:var(--text-secondary)">
                Comparer visuellement Avant / Après et mesurer le poids exact :
              </span>
              <button
                type="button"
                class="btn btn-secondary btn-xs"
                disabled={busy || previewLoading}
                onclick={runComparePreview}
              >
                <Eye size={13} />
                {previewLoading ? 'Rendu en cours...' : 'Aperçu Avant / Après & Poids exact'}
              </button>
            </div>
            {#if comparePreview}
              <SizeDeltaBanner
                beforeBytes={comparePreview.beforeBytes}
                afterBytes={comparePreview.afterBytes}
                label="Mesure réelle exacte (encodeur)"
                subtitle="{comparePreview.width}×{comparePreview.height} px · {outputFormat.toUpperCase()}"
              />
              <BeforeAfterSlider
                beforeSrc={comparePreview.beforeDataUrl}
                afterSrc={comparePreview.afterDataUrl}
                beforeLabel="Avant (Original)"
                afterLabel="Après ({outputFormat.toUpperCase()} q{quality})"
                beforeMeta={fmtBytes(comparePreview.beforeBytes)}
                afterMeta="{fmtBytes(comparePreview.afterBytes)} · {comparePreview.width}×{comparePreview.height} px"
              />
            {/if}
          {/if}
        </div>
      {:else if tool.id === 'image.collage' && files.length > 0}
        {@const cols = Math.min(columns, files.length)}
        {@const rows = Math.ceil(files.length / Math.max(1, columns))}
        {@const cw = cols * cellWidth + (cols + 1) * spacingPx}
        {@const ch = rows * cellWidth + (rows + 1) * spacingPx}
        <div class="estimate-card">
          <div class="estimate-head">
            <span>Aperçu estimé avant validation</span>
            <span class="tabular-nums">Grille {cols}×{rows}</span>
          </div>
          <div class="estimate-metrics">
            <span>Dimensions finales : {cw}×{ch} px ({files.length} image(s))</span>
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
        <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
          Annuler
        </button>
        <button type="button" class="btn btn-primary" disabled={busy || !files.length} onclick={run}>
          <Play size={15} />
          {#if busy}
            Traitement...
          {:else if tool.id === 'image.ocr'}
            Lancer OCR (Tesseract)
          {:else if tool.id === 'image.remove_bg'}
            Détourer le fond (PNG)
          {:else if tool.id === 'image.convert'}
            Convertir
          {:else}
            Valider et exécuter
          {/if}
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
      {#if ocrResult !== null}
        <pre class="ocr-out font-mono">{ocrResult || '(Aucun texte détecté)'}</pre>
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
  .opt-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(225px, 1fr));
    gap: 14px;
    align-items: end;
  }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--text-secondary); }
  .checks-row { display: flex; gap: 18px; flex-wrap: wrap; }
  .check { display: flex; align-items: center; gap: 7px; font-size: 13px; }
  .wb-actions { display: flex; justify-content: flex-end; gap: 10px; }
  .result-banner {
    display: flex; align-items: center; gap: 10px; padding: 12px 14px;
    border-radius: var(--radius-sm); background: var(--success-soft); color: var(--success); font-size: 13px;
  }
  .ocr-out {
    margin: 0; padding: 14px; border-radius: var(--radius-sm);
    background: var(--bg-input); border: 1px solid var(--border-subtle);
    font-size: 12.5px; white-space: pre-wrap; max-height: 260px; overflow-y: auto;
  }
</style>
