<script lang="ts">
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import {
    api,
    formatBackendError,
    type PdfEstimate,
    type PdfInspection,
    type PdfMetadata,
  } from '$lib/services/tauri';
  import FilePickerList from '$lib/components/FilePickerList.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import { ArrowLeft, Play, CheckCircle2, RotateCw, Trash2, FolderOpen } from 'lucide-svelte';

  let tool = $derived(appStore.activeToolDescriptor);
  let files = $state<string[]>([]);
  let busy = $state(false);
  let resultText = $state<string | null>(null);
  let lastOutputPath = $state<string | null>(null);
  let previewText = $state<string | null>(null);
  let replaceOriginal = $state(false);
  let estimate = $state<PdfEstimate | null>(null);

  // Security options
  let secMode = $state<'protect' | 'unlock'>('protect');
  let userPassword = $state('');
  let ownerPassword = $state('');
  let unlockPassword = $state('');
  let allowPrint = $state(true);
  let allowCopy = $state(true);

  // Split options
  let splitMode = $state<'per_page' | 'extract_single'>('per_page');
  let pageSpec = $state('all');

  // Organize options
  let inspection = $state<PdfInspection | null>(null);
  let previewPageNum = $state(1);
  let previewImageUrl = $state<string | null>(null);
  let pageThumbs = $state<Record<number, string>>({});
  let pageOrder = $state<number[]>([]);
  let rotations = $state<Record<number, number>>({});
  let cropMargin = $state(0);

  // Stamp options
  let pageNumbers = $state(true);
  let numberPos = $state('center');
  let watermarkText = $state('');
  let watermarkSize = $state(42);
  let customText = $state('');
  let stampImagePath = $state<string | null>(null);

  // PDF <-> Images
  let imgFormat = $state('png');
  let dpi = $state(150);
  let pageMode = $state('a4');
  let marginPt = $state(24);

  // Metadata & Text export
  let meta = $state<PdfMetadata>({
    title: '',
    author: '',
    subject: '',
    keywords: '',
    creator: '',
    producer: '',
  });
  let stripMeta = $state(false);
  let textExportFormat = $state('md');

  let canReplaceInPlace = $derived(
    tool
      ? ['pdf.organize', 'pdf.compress', 'pdf.watermark', 'pdf.metadata', 'pdf.security'].includes(
          tool.id
        )
      : false
  );

  function fmtBytes(b: number): string {
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} Ko`;
    return `${(b / (1024 * 1024)).toFixed(1)} Mo`;
  }

  $effect(() => {
    const id = tool?.id;
    const currentFiles = [...files];
    const currentDpi = dpi;
    const currentFmt = imgFormat;
    if (!id || currentFiles.length === 0) {
      estimate = null;
      return;
    }
    let cancelled = false;
    api
      .pdfEstimate(
        currentFiles,
        id,
        id === 'pdf.to_images' ? currentDpi : undefined,
        id === 'pdf.to_images' ? currentFmt : undefined
      )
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

  async function loadPreview(path: string, page: number) {
    try {
      const pv = await api.pdfPreviewPage(path, page, 96);
      previewPageNum = page;
      previewImageUrl = pv.dataUrl;
    } catch {
      previewImageUrl = null;
    }
  }

  async function onFilesChanged(next: string[]) {
    resultText = null;
    lastOutputPath = null;
    previewText = null;
    previewImageUrl = null;
    pageThumbs = {};
    if (!next.length) {
      inspection = null;
      return;
    }
    if (tool?.id !== 'pdf.from_images') {
      try {
        const info = await api.pdfInspect(next[0]);
        inspection = info;
        pageOrder = Array.from({ length: info.pageCount }, (_, i) => i + 1);
        rotations = {};
        meta = { ...info.metadata };
        if (info.pageCount > 0) {
          void loadPreview(next[0], 1);
          if (tool?.id === 'pdf.organize') {
            void loadOrganizeThumbnails(next[0], info.pageCount);
          }
        }
      } catch (err) {
        inspection = null;
        if (tool?.id !== 'pdf.security') {
          appStore.notify('error', 'Inspection PDF échouée', formatBackendError(err));
        }
      }
    }
  }

  async function loadOrganizeThumbnails(path: string, total: number) {
    const cap = Math.min(total, 24);
    for (let p = 1; p <= cap; p++) {
      if (files[0] !== path) break;
      try {
        const pv = await api.pdfPreviewPage(path, p, 72);
        pageThumbs = { ...pageThumbs, [p]: pv.dataUrl };
      } catch {
        break;
      }
    }
  }

  function rotatePage(p: number) {
    rotations = { ...rotations, [p]: ((rotations[p] ?? 0) + 90) % 360 };
  }

  function removePage(idx: number) {
    pageOrder = pageOrder.filter((_, i) => i !== idx);
  }

  function movePage(idx: number, dir: -1 | 1) {
    const target = idx + dir;
    if (target < 0 || target >= pageOrder.length) return;
    const copy = [...pageOrder];
    [copy[idx], copy[target]] = [copy[target], copy[idx]];
    pageOrder = copy;
  }

  async function pickStampImage() {
    const sel = await open({
      multiple: false,
      filters: [{ name: 'Image', extensions: ['png', 'jpg', 'jpeg', 'webp'] }],
    });
    if (typeof sel === 'string') stampImagePath = sel;
  }

  async function pickOutputFile(defaultName: string, ext: string): Promise<string | null> {
    const chosen = await save({
      defaultPath: defaultName,
      filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
    });
    return chosen ?? null;
  }

  async function pickOutputDir(): Promise<string | null> {
    const chosen = await open({ directory: true, multiple: false });
    return typeof chosen === 'string' ? chosen : null;
  }

  async function runTool() {
    if (!tool || files.length === 0) {
      appStore.notify('warning', 'Aucun fichier sélectionné');
      return;
    }
    busy = true;
    resultText = null;
    lastOutputPath = null;
    previewText = null;
    try {
      switch (tool.id) {
        case 'pdf.merge': {
          const out = await pickOutputFile('fusion.pdf', 'pdf');
          if (!out) break;
          const r = await api.pdfMerge(files, out);
          lastOutputPath = r.outputPath;
          resultText = `${r.pageCount} pages fusionnées → ${r.outputPath}`;
          break;
        }
        case 'pdf.split': {
          const dir = await pickOutputDir();
          if (!dir) break;
          const list = await api.pdfSplit(files[0], dir, splitMode, pageSpec);
          lastOutputPath = list[0] ?? dir;
          resultText = `${list.length} fichier(s) PDF créé(s) dans ${dir}`;
          break;
        }
        case 'pdf.organize': {
          const useReplace = replaceOriginal && canReplaceInPlace;
          const out = useReplace ? null : await pickOutputFile('organise.pdf', 'pdf');
          if (!useReplace && !out) break;
          const crop: [number, number, number, number] | null =
            cropMargin > 0 ? [cropMargin, cropMargin, cropMargin, cropMargin] : null;
          const r = await api.pdfOrganize(files[0], out, pageOrder, rotations, crop, useReplace);
          lastOutputPath = r.outputPath;
          resultText = `Document mis à jour (${r.pageCount} pages) → ${r.outputPath}`;
          break;
        }
        case 'pdf.compress': {
          const useReplace = replaceOriginal && canReplaceInPlace;
          const out = useReplace ? null : await pickOutputFile('compresse.pdf', 'pdf');
          if (!useReplace && !out) break;
          const r = await api.pdfCompress(files[0], out, useReplace);
          lastOutputPath = r.outputPath;
          resultText = `Gain ${r.savedPercent}% (${r.originalBytes} → ${r.compressedBytes} octets, ${r.prunedObjects} objets purgés) → ${r.outputPath}`;
          break;
        }
        case 'pdf.watermark': {
          const useReplace = replaceOriginal && canReplaceInPlace;
          const out = useReplace ? null : await pickOutputFile('annote.pdf', 'pdf');
          if (!useReplace && !out) break;
          const r = await api.pdfStamp(
            files[0],
            out,
            {
              pageNumbers,
              numberPosition: numberPos,
              watermarkText: watermarkText || null,
              watermarkSize,
              customText: customText || null,
              imagePath: stampImagePath,
            },
            useReplace
          );
          lastOutputPath = r.outputPath;
          resultText = `PDF annoté enregistré → ${r.outputPath}`;
          break;
        }
        case 'pdf.to_images': {
          const dir = await pickOutputDir();
          if (!dir) break;
          const list = await api.pdfToImages(files[0], dir, imgFormat, dpi, pageSpec);
          lastOutputPath = list[0] ?? dir;
          resultText = `${list.length} image(s) exportée(s) en ${imgFormat.toUpperCase()} (${dpi} DPI) dans ${dir}`;
          break;
        }
        case 'pdf.from_images': {
          const out = await pickOutputFile('images.pdf', 'pdf');
          if (!out) break;
          const r = await api.imagesToPdf(files, out, pageMode, marginPt);
          lastOutputPath = r.outputPath;
          resultText = `PDF de ${r.pageCount} page(s) créé → ${r.outputPath}`;
          break;
        }
        case 'pdf.metadata': {
          const useReplace = replaceOriginal && canReplaceInPlace;
          const out = useReplace ? null : await pickOutputFile('metadata.pdf', 'pdf');
          if (!useReplace && !out) break;
          const r = await api.pdfUpdateMetadata(files[0], out, meta, stripMeta, useReplace);
          lastOutputPath = r.outputPath;
          resultText = stripMeta
            ? `Métadonnées supprimées → ${r.outputPath}`
            : `Métadonnées mises à jour → ${r.outputPath}`;
          break;
        }
        case 'pdf.security': {
          const useReplace = replaceOriginal && canReplaceInPlace;
          if (secMode === 'protect') {
            if (!userPassword && !ownerPassword) {
              appStore.notify('warning', 'Saisissez au moins un mot de passe');
              break;
            }
            const out = useReplace ? null : await pickOutputFile('protege.pdf', 'pdf');
            if (!useReplace && !out) break;
            const r = await api.pdfProtect(
              files[0],
              out,
              userPassword,
              ownerPassword,
              useReplace,
              allowPrint,
              allowCopy
            );
            lastOutputPath = r.outputPath;
            resultText = `PDF chiffré en AES-128 (${r.pageCount} pages) → ${r.outputPath}`;
          } else {
            if (!unlockPassword) {
              appStore.notify('warning', 'Saisissez le mot de passe du document');
              break;
            }
            const out = useReplace ? null : await pickOutputFile('deverrouille.pdf', 'pdf');
            if (!useReplace && !out) break;
            const r = await api.pdfUnlock(files[0], out, unlockPassword, useReplace);
            lastOutputPath = r.outputPath;
            resultText = `PDF déverrouillé (${r.pageCount} pages) → ${r.outputPath}`;
          }
          break;
        }
      }
      if (resultText) {
        appStore.notify('success', 'Traitement PDF terminé', resultText);
        await appStore.refreshDashboard();
      }
    } catch (err) {
      appStore.notify('error', 'Erreur PDF', formatBackendError(err));
    } finally {
      busy = false;
    }
  }

  async function runTextExport() {
    if (!files.length) return;
    const ext = textExportFormat === 'html' ? 'html' : textExportFormat === 'md' ? 'md' : 'txt';
    const out = await pickOutputFile(`extraction.${ext}`, ext);
    if (!out) return;
    busy = true;
    try {
      const res = await api.pdfExportText(files[0], out, textExportFormat, pageSpec);
      resultText = `Texte exporté (${res.outputBytes} octets) → ${res.outputPath}`;
      previewText = res.preview;
      appStore.notify('success', 'Extraction réussie');
    } catch (err) {
      appStore.notify('error', 'Extraction échouée', formatBackendError(err));
    } finally {
      busy = false;
    }
  }

  async function runExtractImages() {
    if (!files.length) return;
    const dir = await pickOutputDir();
    if (!dir) return;
    busy = true;
    try {
      const list = await api.pdfExtractImages(files[0], dir);
      resultText = `${list.length} image(s) embarquée(s) extraite(s) vers ${dir}`;
      appStore.notify('success', 'Images extraites', resultText);
    } catch (err) {
      appStore.notify('error', 'Extraction images échouée', formatBackendError(err));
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
      <span class="badge badge-ready">Natif Rust</span>
    </div>

    <ToolGuideBanner toolId={tool.id} />

    <div class="panel wb-card">
      <FilePickerList
        bind:files
        multiple={tool.id === 'pdf.merge' || tool.id === 'pdf.from_images'}
        extensions={tool.id === 'pdf.from_images' ? ['png', 'jpg', 'jpeg', 'webp', 'bmp'] : ['pdf']}
        label={tool.id === 'pdf.from_images' ? 'Sélectionner des images' : 'Sélectionner un ou plusieurs PDF'}
        onchanged={onFilesChanged}
      />

      {#if inspection && previewImageUrl && tool.id !== 'pdf.from_images'}
        <div class="pdf-preview-strip">
          <img class="pv-thumb" src={previewImageUrl} alt="Aperçu page PDF" />
          <div class="pv-meta">
            <div><strong>{inspection.fileName}</strong> · <span class="tabular-nums">{inspection.pageCount} page(s)</span> · PDF {inspection.pdfVersion}</div>
            {#if inspection.pageCount > 1}
              <div class="pv-nav">
                <button type="button" class="btn btn-secondary btn-xs" disabled={previewPageNum <= 1} onclick={() => loadPreview(files[0], previewPageNum - 1)}>Préc.</button>
                <span class="tabular-nums">Page {previewPageNum} / {inspection.pageCount}</span>
                <button type="button" class="btn btn-secondary btn-xs" disabled={previewPageNum >= inspection.pageCount} onclick={() => loadPreview(files[0], previewPageNum + 1)}>Suiv.</button>
              </div>
            {/if}
          </div>
        </div>
      {/if}

      {#if tool.id === 'pdf.split'}
        <div class="opt-grid">
          <label class="field">
            <span>Mode</span>
            <select class="select" bind:value={splitMode}>
              <option value="per_page">1 PDF par page</option>
              <option value="extract_single">Extraire la sélection en 1 PDF</option>
            </select>
          </label>
          <label class="field">
            <span>Pages (ex: all ou 1-3, 5)</span>
            <input class="input" type="text" bind:value={pageSpec} />
          </label>
        </div>
      {:else if tool.id === 'pdf.organize' && inspection}
        <div class="opt-grid">
          <label class="field">
            <span>Rognage uniforme des marges (points pt)</span>
            <input class="input tabular-nums" type="number" min="0" max="150" bind:value={cropMargin} />
          </label>
        </div>
        <div class="pages-list">
          {#each pageOrder as p, i (p + '-' + i)}
            <div class="page-chip">
              {#if pageThumbs[p]}
                <div class="page-thumb-wrap">
                  <img
                    src={pageThumbs[p]}
                    alt="Page {p}"
                    style="transform: rotate({rotations[p] ?? 0}deg)"
                  />
                </div>
              {/if}
              <div class="page-chip-foot">
                <span class="tabular-nums">P.{p} ({rotations[p] ?? 0}°)</span>
                <div class="chip-actions">
                  <button type="button" class="mini" onclick={() => movePage(i, -1)}>↑</button>
                  <button type="button" class="mini" onclick={() => movePage(i, 1)}>↓</button>
                  <button type="button" class="mini" title="Pivoter +90°" onclick={() => rotatePage(p)}>
                    <RotateCw size={12} />
                  </button>
                  <button type="button" class="mini danger" title="Supprimer" onclick={() => removePage(i)}>
                    <Trash2 size={12} />
                  </button>
                </div>
              </div>
            </div>
          {/each}
        </div>
      {:else if tool.id === 'pdf.watermark'}
        <div class="opt-grid">
          <label class="check">
            <input type="checkbox" bind:checked={pageNumbers} />
            <span>Ajouter les numéros de page</span>
          </label>
          <label class="field">
            <span>Position numérotation</span>
            <select class="select" bind:value={numberPos}>
              <option value="center">Bas centré</option>
              <option value="left">Bas gauche</option>
              <option value="right">Bas droite</option>
            </select>
          </label>
          <label class="field">
            <span>Texte du filigrane (diagonale)</span>
            <input class="input" type="text" placeholder="CONFIDENTIEL" bind:value={watermarkText} />
          </label>
          <label class="field">
            <span>Taille du filigrane</span>
            <input class="input tabular-nums" type="number" min="14" max="120" bind:value={watermarkSize} />
          </label>
          <label class="field">
            <span>Texte libre en haut de page</span>
            <input class="input" type="text" placeholder="Optionnel" bind:value={customText} />
          </label>
          <div class="field">
            <span>Image / tampon optionnel</span>
            <button type="button" class="btn btn-secondary" onclick={pickStampImage}>
              {stampImagePath ? 'Image sélectionnée' : 'Choisir une image...'}
            </button>
          </div>
        </div>
      {:else if tool.id === 'pdf.to_images'}
        <div class="opt-grid">
          <label class="field">
            <span>Format de sortie</span>
            <select class="select" bind:value={imgFormat}>
              <option value="png">PNG (sans perte)</option>
              <option value="jpg">JPEG</option>
              <option value="webp">WebP</option>
            </select>
          </label>
          <label class="field">
            <span>Résolution (DPI)</span>
            <input class="input tabular-nums" type="number" min="72" max="300" bind:value={dpi} />
          </label>
          <label class="field">
            <span>Pages (all ou 1-3, 5)</span>
            <input class="input" type="text" bind:value={pageSpec} />
          </label>
        </div>
      {:else if tool.id === 'pdf.from_images'}
        <div class="opt-grid">
          <label class="field">
            <span>Format de page</span>
            <select class="select" bind:value={pageMode}>
              <option value="a4">A4 centré</option>
              <option value="letter">US Letter centré</option>
              <option value="fit">Ajusté à chaque image</option>
            </select>
          </label>
          <label class="field">
            <span>Marge (pt)</span>
            <input class="input tabular-nums" type="number" min="0" max="100" bind:value={marginPt} />
          </label>
        </div>
      {:else if tool.id === 'pdf.metadata'}
        <div class="opt-grid">
          <label class="field"><span>Titre</span><input class="input" bind:value={meta.title} /></label>
          <label class="field"><span>Auteur</span><input class="input" bind:value={meta.author} /></label>
          <label class="field"><span>Sujet</span><input class="input" bind:value={meta.subject} /></label>
          <label class="field"><span>Mots-clés</span><input class="input" bind:value={meta.keywords} /></label>
          <label class="check">
            <input type="checkbox" bind:checked={stripMeta} />
            <span>Purger toutes les métadonnées (Info + XMP)</span>
          </label>
          <div class="field">
            <span>Export texte (TXT / Markdown / HTML)</span>
            <div class="inline-row">
              <select class="select" bind:value={textExportFormat}>
                <option value="md">Markdown (.md)</option>
                <option value="txt">Texte brut (.txt)</option>
                <option value="html">HTML (.html)</option>
              </select>
              <button type="button" class="btn btn-secondary" disabled={busy || !files.length} onclick={runTextExport}>
                Exporter texte
              </button>
              <button type="button" class="btn btn-secondary" disabled={busy || !files.length} onclick={runExtractImages}>
                Extraire images
              </button>
            </div>
          </div>
        </div>
      {:else if tool.id === 'pdf.security'}
        <div class="opt-grid">
          <label class="field">
            <span>Action sécurité PDF</span>
            <select class="select" bind:value={secMode}>
              <option value="protect">Protéger par mot de passe (AES-128)</option>
              <option value="unlock">Déverrouiller un PDF protégé</option>
            </select>
          </label>
          {#if secMode === 'protect'}
            <label class="field">
              <span>Mot de passe ouverture (utilisateur)</span>
              <input class="input" type="password" placeholder="Requis à l’ouverture" bind:value={userPassword} />
            </label>
            <label class="field">
              <span>Mot de passe propriétaire (optionnel)</span>
              <input class="input" type="password" placeholder="Permissions complètes" bind:value={ownerPassword} />
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={allowPrint} />
              <span>Autoriser l’impression</span>
            </label>
            <label class="check">
              <input type="checkbox" bind:checked={allowCopy} />
              <span>Autoriser la copie de texte</span>
            </label>
          {:else}
            <label class="field">
              <span>Mot de passe actuel du PDF</span>
              <input class="input" type="password" placeholder="Mot de passe du document" bind:value={unlockPassword} />
            </label>
          {/if}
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
            <span>{estimate.summary}</span>
            {#if tool.id === 'pdf.organize' && pageOrder.length > 0}
              <span>· {pageOrder.length} page(s) conservée(s)</span>
            {/if}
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
        <button type="button" class="btn btn-primary" disabled={busy || !files.length} onclick={runTool}>
          <Play size={15} /> {busy ? 'Traitement en cours...' : 'Valider et exécuter'}
        </button>
      </div>

      {#if resultText}
        <div class="result-banner">
          <CheckCircle2 size={16} />
          <span style="flex:1">{resultText}</span>
          {#if lastOutputPath}
            <button
              type="button"
              class="btn btn-secondary btn-xs"
              onclick={() => api.revealInExplorer(lastOutputPath!)}
            >
              <FolderOpen size={13} /> Ouvrir dossier
            </button>
          {/if}
        </div>
      {/if}

      {#if previewText}
        <pre class="text-preview font-mono">{previewText}</pre>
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

  .wb-title h1 {
    font-size: 20px;
  }

  .wb-title p {
    margin: 2px 0 0;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .wb-ico {
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    color: var(--accent);
  }

  .wb-card {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .opt-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 12px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--text-primary);
  }

  .inline-row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .pages-list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 8px;
  }

  .page-chip {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 12.5px;
  }

  .page-thumb-wrap {
    height: 112px;
    display: grid;
    place-items: center;
    background: var(--bg-input);
    border-radius: 4px;
    overflow: hidden;
  }

  .page-thumb-wrap img {
    max-height: 100px;
    max-width: 100%;
    transition: transform var(--transition-fast);
    background: #fff;
  }

  .page-chip-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .chip-actions {
    display: flex;
    gap: 4px;
  }

  .mini {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    color: var(--text-secondary);
  }
  .mini:hover {
    background: var(--bg-card-hover);
    color: var(--text-primary);
  }
  .mini.danger:hover {
    color: var(--danger);
  }

  .wb-actions {
    display: flex;
    justify-content: flex-end;
  }

  .result-banner {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--radius-sm);
    background: var(--success-soft);
    color: var(--success);
    font-size: 13px;
    font-weight: 500;
  }

  .text-preview {
    margin: 0;
    padding: 14px;
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    border: 1px solid var(--border-subtle);
    font-size: 12px;
    max-height: 240px;
    overflow: auto;
    white-space: pre-wrap;
  }

  .pdf-preview-strip {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }

  .pv-thumb {
    width: 72px;
    height: auto;
    border-radius: 4px;
    background: #fff;
    border: 1px solid var(--border-strong);
  }

  .pv-meta {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12.5px;
  }

  .pv-nav {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .btn-xs {
    min-height: 26px;
    padding: 0 8px;
    font-size: 11px;
  }
</style>
