<script lang="ts">
  import { onMount } from 'svelte';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import {
    api,
    formatBackendError,
    type OfficeEnginesStatus,
    type OfficeEstimate,
    type PdfEstimate,
  } from '$lib/services/tauri';
  import FilePickerList from '$lib/components/FilePickerList.svelte';
  import VisualOrderOrganizer, {
    type OrganizedMediaItem,
  } from '$lib/components/VisualOrderOrganizer.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import {
    ArrowLeft,
    ArrowLeftRight,
    CheckCircle2,
    FolderOpen,
    Play,
  } from 'lucide-svelte';

  type Direction = 'from_pdf' | 'to_pdf';
  type ConvGroup = 'Images & Vecteur' | 'Bureautique' | 'Web, Ebook & Données' | 'Archivage';

  interface FormatTarget {
    id: string;
    direction: Direction;
    group: ConvGroup;
    badge: string;
    label: string;
    hint: string;
    inExts: string[];
    outExt: string;
    multiple?: boolean;
    kind: 'pdf_images' | 'images_pdf' | 'pdf_text' | 'office';
    param?: string;
    native: boolean;
  }

  const formatTargets: FormatTarget[] = [
    // PDF -> Autres formats
    {
      id: 'pdf_to_jpg',
      direction: 'from_pdf',
      group: 'Images & Vecteur',
      badge: 'JPG',
      label: 'PDF → JPEG',
      hint: 'Photos & partage léger',
      inExts: ['pdf'],
      outExt: 'jpg',
      kind: 'pdf_images',
      param: 'jpg',
      native: true,
    },
    {
      id: 'pdf_to_png',
      direction: 'from_pdf',
      group: 'Images & Vecteur',
      badge: 'PNG',
      label: 'PDF → PNG',
      hint: 'Rendu net sans perte',
      inExts: ['pdf'],
      outExt: 'png',
      kind: 'pdf_images',
      param: 'png',
      native: true,
    },
    {
      id: 'pdf_to_webp',
      direction: 'from_pdf',
      group: 'Images & Vecteur',
      badge: 'WEBP',
      label: 'PDF → WebP',
      hint: 'Image web optimisée',
      inExts: ['pdf'],
      outExt: 'webp',
      kind: 'pdf_images',
      param: 'webp',
      native: true,
    },
    {
      id: 'pdf_to_tiff',
      direction: 'from_pdf',
      group: 'Images & Vecteur',
      badge: 'TIFF',
      label: 'PDF → TIFF',
      hint: 'Impression & scan pro',
      inExts: ['pdf'],
      outExt: 'tiff',
      kind: 'pdf_images',
      param: 'tiff',
      native: true,
    },
    {
      id: 'pdf_to_bmp',
      direction: 'from_pdf',
      group: 'Images & Vecteur',
      badge: 'BMP',
      label: 'PDF → BMP',
      hint: 'Bitmap non compressé',
      inExts: ['pdf'],
      outExt: 'bmp',
      kind: 'pdf_images',
      param: 'bmp',
      native: true,
    },
    {
      id: 'pdf_to_svg',
      direction: 'from_pdf',
      group: 'Images & Vecteur',
      badge: 'SVG',
      label: 'PDF → SVG',
      hint: 'Conteneur SVG web/éditeur',
      inExts: ['pdf'],
      outExt: 'svg',
      kind: 'pdf_images',
      param: 'svg',
      native: true,
    },
    {
      id: 'pdf_to_word',
      direction: 'from_pdf',
      group: 'Bureautique',
      badge: 'DOCX',
      label: 'PDF → Word',
      hint: 'Éditable, visuel ou OCR',
      inExts: ['pdf'],
      outExt: 'docx',
      kind: 'office',
      param: 'pdf_to_word',
      native: true,
    },
    {
      id: 'pdf_to_excel',
      direction: 'from_pdf',
      group: 'Bureautique',
      badge: 'XLSX',
      label: 'PDF → Excel',
      hint: 'Classeur OOXML colonnes',
      inExts: ['pdf'],
      outExt: 'xlsx',
      kind: 'office',
      param: 'pdf_to_excel',
      native: true,
    },
    {
      id: 'pdf_to_ppt',
      direction: 'from_pdf',
      group: 'Bureautique',
      badge: 'PPTX',
      label: 'PDF → PowerPoint',
      hint: '1 diapo 16:9 par page',
      inExts: ['pdf'],
      outExt: 'pptx',
      kind: 'office',
      param: 'pdf_to_ppt',
      native: true,
    },
    {
      id: 'pdf_to_csv',
      direction: 'from_pdf',
      group: 'Bureautique',
      badge: 'CSV',
      label: 'PDF → CSV',
      hint: 'Tableau texte structuré',
      inExts: ['pdf'],
      outExt: 'csv',
      kind: 'office',
      param: 'pdf_to_csv',
      native: true,
    },
    {
      id: 'pdf_to_md',
      direction: 'from_pdf',
      group: 'Web, Ebook & Données',
      badge: 'MD',
      label: 'PDF → Markdown',
      hint: 'Notes & documentation',
      inExts: ['pdf'],
      outExt: 'md',
      kind: 'pdf_text',
      param: 'md',
      native: true,
    },
    {
      id: 'pdf_to_txt',
      direction: 'from_pdf',
      group: 'Web, Ebook & Données',
      badge: 'TXT',
      label: 'PDF → Texte brut',
      hint: 'Extraction texte UTF-8',
      inExts: ['pdf'],
      outExt: 'txt',
      kind: 'pdf_text',
      param: 'txt',
      native: true,
    },
    {
      id: 'pdf_to_html',
      direction: 'from_pdf',
      group: 'Web, Ebook & Données',
      badge: 'HTML',
      label: 'PDF → HTML',
      hint: 'Page web structurée',
      inExts: ['pdf'],
      outExt: 'html',
      kind: 'pdf_text',
      param: 'html',
      native: true,
    },
    {
      id: 'pdf_to_json',
      direction: 'from_pdf',
      group: 'Web, Ebook & Données',
      badge: 'JSON',
      label: 'PDF → JSON',
      hint: 'Données par page/ligne',
      inExts: ['pdf'],
      outExt: 'json',
      kind: 'pdf_text',
      param: 'json',
      native: true,
    },
    {
      id: 'pdf_to_rtf',
      direction: 'from_pdf',
      group: 'Web, Ebook & Données',
      badge: 'RTF',
      label: 'PDF → RTF',
      hint: 'Rich Text universel',
      inExts: ['pdf'],
      outExt: 'rtf',
      kind: 'pdf_text',
      param: 'rtf',
      native: true,
    },
    {
      id: 'pdf_to_epub',
      direction: 'from_pdf',
      group: 'Web, Ebook & Données',
      badge: 'EPUB',
      label: 'PDF → EPUB',
      hint: 'Livre numérique liseuse',
      inExts: ['pdf'],
      outExt: 'epub',
      kind: 'office',
      param: 'pdf_to_epub',
      native: true,
    },
    {
      id: 'pdf_to_pdfa',
      direction: 'from_pdf',
      group: 'Archivage',
      badge: 'PDF/A',
      label: 'PDF → PDF/A-2b',
      hint: 'Archivage légal long terme',
      inExts: ['pdf'],
      outExt: 'pdf',
      kind: 'office',
      param: 'pdf_to_pdfa',
      native: false,
    },

    // Tous formats -> PDF
    {
      id: 'jpg_to_pdf',
      direction: 'to_pdf',
      group: 'Images & Vecteur',
      badge: 'JPG',
      label: 'JPEG → PDF',
      hint: '1 ou plusieurs JPEG en PDF',
      inExts: ['jpg', 'jpeg'],
      outExt: 'pdf',
      multiple: true,
      kind: 'images_pdf',
      native: true,
    },
    {
      id: 'png_to_pdf',
      direction: 'to_pdf',
      group: 'Images & Vecteur',
      badge: 'PNG',
      label: 'PNG → PDF',
      hint: 'Captures & images PNG',
      inExts: ['png'],
      outExt: 'pdf',
      multiple: true,
      kind: 'images_pdf',
      native: true,
    },
    {
      id: 'webp_to_pdf',
      direction: 'to_pdf',
      group: 'Images & Vecteur',
      badge: 'WEBP',
      label: 'WebP → PDF',
      hint: 'Conversion directe WebP',
      inExts: ['webp'],
      outExt: 'pdf',
      multiple: true,
      kind: 'images_pdf',
      native: true,
    },
    {
      id: 'tiff_bmp_to_pdf',
      direction: 'to_pdf',
      group: 'Images & Vecteur',
      badge: 'TIFF/BMP',
      label: 'TIFF / BMP → PDF',
      hint: 'Scans TIFF & bitmaps',
      inExts: ['tif', 'tiff', 'bmp', 'png', 'jpg', 'jpeg', 'webp'],
      outExt: 'pdf',
      multiple: true,
      kind: 'images_pdf',
      native: true,
    },
    {
      id: 'word_to_pdf',
      direction: 'to_pdf',
      group: 'Bureautique',
      badge: 'WORD',
      label: 'Word → PDF',
      hint: 'DOCX natif (+ DOC/ODT)',
      inExts: ['docx', 'doc', 'odt'],
      outExt: 'pdf',
      kind: 'office',
      param: 'word_to_pdf',
      native: true,
    },
    {
      id: 'excel_to_pdf',
      direction: 'to_pdf',
      group: 'Bureautique',
      badge: 'EXCEL',
      label: 'Excel → PDF',
      hint: 'XLSX / ODS natif (+ XLS)',
      inExts: ['xlsx', 'ods', 'xls'],
      outExt: 'pdf',
      kind: 'office',
      param: 'excel_to_pdf',
      native: true,
    },
    {
      id: 'ppt_to_pdf',
      direction: 'to_pdf',
      group: 'Bureautique',
      badge: 'PPTX',
      label: 'PowerPoint → PDF',
      hint: 'PPTX / ODP natif (+ PPT)',
      inExts: ['pptx', 'odp', 'ppt'],
      outExt: 'pdf',
      kind: 'office',
      param: 'ppt_to_pdf',
      native: true,
    },
    {
      id: 'csv_to_pdf',
      direction: 'to_pdf',
      group: 'Bureautique',
      badge: 'CSV',
      label: 'CSV → PDF',
      hint: 'Tableau A4 paysage',
      inExts: ['csv'],
      outExt: 'pdf',
      kind: 'office',
      param: 'csv_to_pdf',
      native: true,
    },
    {
      id: 'md_to_pdf',
      direction: 'to_pdf',
      group: 'Web, Ebook & Données',
      badge: 'MD/TXT',
      label: 'Markdown / TXT → PDF',
      hint: 'Document paginé A4',
      inExts: ['md', 'txt'],
      outExt: 'pdf',
      kind: 'office',
      param: 'md_to_pdf',
      native: true,
    },
    {
      id: 'html_to_pdf',
      direction: 'to_pdf',
      group: 'Web, Ebook & Données',
      badge: 'HTML',
      label: 'HTML → PDF',
      hint: 'Page HTML / HTM vers PDF',
      inExts: ['html', 'htm'],
      outExt: 'pdf',
      kind: 'office',
      param: 'html_to_pdf',
      native: true,
    },
    {
      id: 'epub_to_pdf',
      direction: 'to_pdf',
      group: 'Web, Ebook & Données',
      badge: 'EPUB',
      label: 'EPUB → PDF',
      hint: 'Livre EPUB vers A4 PDF',
      inExts: ['epub'],
      outExt: 'pdf',
      kind: 'office',
      param: 'epub_to_pdf',
      native: true,
    },
    {
      id: 'rtf_to_pdf',
      direction: 'to_pdf',
      group: 'Web, Ebook & Données',
      badge: 'RTF',
      label: 'RTF → PDF',
      hint: 'Rich Text vers PDF',
      inExts: ['rtf'],
      outExt: 'pdf',
      kind: 'office',
      param: 'rtf_to_pdf',
      native: true,
    },
    {
      id: 'json_to_pdf',
      direction: 'to_pdf',
      group: 'Web, Ebook & Données',
      badge: 'JSON/XML',
      label: 'JSON / XML / Log → PDF',
      hint: 'Rapport structuré paginé',
      inExts: ['json', 'xml', 'log'],
      outExt: 'pdf',
      kind: 'office',
      param: 'json_to_pdf',
      native: true,
    },
  ];

  const groups: ConvGroup[] = [
    'Images & Vecteur',
    'Bureautique',
    'Web, Ebook & Données',
    'Archivage',
  ];

  let tool = $derived(appStore.activeToolDescriptor);
  let direction = $state<Direction>('from_pdf');
  let selectedId = $state<string>('pdf_to_jpg');
  let files = $state<string[]>([]);
  let orderedImgItems = $state<OrganizedMediaItem[]>([]);
  let officeStatus = $state<OfficeEnginesStatus | null>(null);
  let dpi = $state(150);
  let pageSpec = $state('all');
  let pageMode = $state<'a4' | 'letter' | 'fit'>('a4');
  let marginPt = $state(24);
  let officeEngine = $state('auto');
  let replaceOriginal = $state(false);
  let previewThumb = $state<string | null>(null);
  let previewText = $state<string | null>(null);
  let pdfEst = $state<PdfEstimate | null>(null);
  let offEst = $state<OfficeEstimate | null>(null);
  let busy = $state(false);
  let resultMsg = $state<string | null>(null);
  let lastOutputPath = $state<string | null>(null);
  let engineUsed = $state<string | null>(null);
  let notes = $state<string | null>(null);

  let targetsForDirection = $derived(formatTargets.filter((t) => t.direction === direction));
  let activeTarget = $derived(
    formatTargets.find((t) => t.id === selectedId) ?? targetsForDirection[0]
  );

  let canReplaceInPlace = $derived(
    activeTarget.kind === 'office' ||
      (activeTarget.kind === 'images_pdf' && files.length === 1)
  );

  onMount(async () => {
    const seeded = appStore.consumePendingToolFiles();
    if (seeded && seeded.length > 0 && seeded[0].toLowerCase().endsWith('.pdf')) {
      direction = 'from_pdf';
      files = seeded;
      void onFilesChanged(seeded);
    }
    try {
      officeStatus = await api.officeGetStatus();
    } catch {
      officeStatus = null;
    }
  });

  function switchDirection(nextDir: Direction) {
    if (direction === nextDir) return;
    direction = nextDir;
    const first = formatTargets.find((t) => t.direction === nextDir);
    if (first) selectedId = first.id;
    files = [];
    orderedImgItems = [];
    previewThumb = null;
    previewText = null;
    resultMsg = null;
    lastOutputPath = null;
  }

  function selectTarget(t: FormatTarget) {
    const keepSamePdf =
      direction === 'from_pdf' &&
      activeTarget.direction === 'from_pdf' &&
      files.length > 0 &&
      files[0].toLowerCase().endsWith('.pdf');
    selectedId = t.id;
    if (!keepSamePdf) {
      files = [];
      orderedImgItems = [];
      previewThumb = null;
    }
    previewText = null;
    resultMsg = null;
    lastOutputPath = null;
  }

  async function onFilesChanged(next: string[]) {
    resultMsg = null;
    lastOutputPath = null;
    previewText = null;
    previewThumb = null;
    if (next.length > 0 && direction === 'from_pdf') {
      try {
        const pv = await api.pdfPreviewPage(next[0], 1, 88);
        previewThumb = pv.dataUrl;
      } catch {
        previewThumb = null;
      }
    }
  }

  $effect(() => {
    const t = activeTarget;
    const f = [...files];
    const d = dpi;
    if (f.length === 0) {
      pdfEst = null;
      offEst = null;
      return;
    }
    let cancelled = false;
    if (t.kind === 'pdf_images') {
      api
        .pdfEstimate(f, 'pdf.to_images', d, t.param ?? 'png')
        .then((r) => {
          if (!cancelled) {
            pdfEst = r;
            offEst = null;
          }
        })
        .catch(() => {
          if (!cancelled) pdfEst = null;
        });
    } else if (t.kind === 'images_pdf') {
      api
        .pdfEstimate(f, 'pdf.from_images')
        .then((r) => {
          if (!cancelled) {
            pdfEst = r;
            offEst = null;
          }
        })
        .catch(() => {
          if (!cancelled) pdfEst = null;
        });
    } else if (t.kind === 'office' && t.param) {
      api
        .officeEstimate(f[0], t.param)
        .then((r) => {
          if (!cancelled) {
            offEst = r;
            pdfEst = null;
          }
        })
        .catch(() => {
          if (!cancelled) offEst = null;
        });
    } else {
      pdfEst = null;
      offEst = null;
    }
    return () => {
      cancelled = true;
    };
  });

  function fmtBytes(b: number): string {
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} Ko`;
    return `${(b / (1024 * 1024)).toFixed(1)} Mo`;
  }

  async function runConversion() {
    if (!files.length) return;
    const t = activeTarget;
    busy = true;
    resultMsg = null;
    lastOutputPath = null;
    previewText = null;
    engineUsed = null;
    notes = null;

    try {
      if (t.kind === 'pdf_images') {
        const dir = await open({ directory: true, multiple: false });
        if (typeof dir !== 'string') return;
        const fmt = t.param ?? 'png';
        const list = await api.pdfToImages(files[0], dir, fmt, dpi, pageSpec);
        lastOutputPath = list[0] ?? dir;
        engineUsed = `Moteur natif Rust (hayro → ${fmt.toUpperCase()})`;
        resultMsg = `${list.length} fichier(s) ${fmt.toUpperCase()} exporté(s) dans ${dir}`;
      } else if (t.kind === 'images_pdf') {
        const useReplace = replaceOriginal && files.length === 1;
        let out: string | null = null;
        if (!useReplace) {
          out = await save({
            defaultPath: 'document_images.pdf',
            filters: [{ name: 'PDF', extensions: ['pdf'] }],
          });
          if (!out) return;
        }
        const configs = orderedImgItems.map((it) => ({
          rotateDeg: it.rotateDeg,
          label: it.label.trim() ? it.label.trim() : null,
        }));
        const r = await api.imagesToPdf(files, out, pageMode, marginPt, useReplace, configs);
        lastOutputPath = r.outputPath;
        engineUsed = 'Moteur natif Rust (image → lopdf)';
        resultMsg = `PDF de ${r.pageCount} page(s) (${fmtBytes(r.outputBytes)}) → ${r.outputPath}`;
      } else if (t.kind === 'pdf_text') {
        const fmt = t.param ?? 'txt';
        const out = await save({
          defaultPath: `export.${t.outExt}`,
          filters: [{ name: t.outExt.toUpperCase(), extensions: [t.outExt] }],
        });
        if (!out) return;
        const r = await api.pdfExportText(files[0], out, fmt, pageSpec);
        lastOutputPath = r.outputPath;
        previewText = r.preview;
        engineUsed = `Moteur natif Rust (lopdf → ${t.outExt.toUpperCase()})`;
        resultMsg = `Export ${t.outExt.toUpperCase()} (${fmtBytes(r.outputBytes)}) → ${r.outputPath}`;
      } else if (t.kind === 'office' && t.param) {
        const useReplace = replaceOriginal;
        let out: string | null = null;
        if (!useReplace) {
          out = await save({
            defaultPath: `conversion.${t.outExt}`,
            filters: [{ name: t.outExt.toUpperCase(), extensions: [t.outExt] }],
          });
          if (!out) return;
        }
        const r = await api.officeConvert(files[0], out, t.param, officeEngine, useReplace);
        lastOutputPath = r.outputPath;
        engineUsed = r.engineUsed;
        notes = r.notes;
        resultMsg = `${r.outputPath} (${fmtBytes(r.outputBytes)})`;
      }

      if (resultMsg) {
        appStore.notify('success', `${t.label} terminé`, engineUsed ?? undefined);
        await appStore.refreshDashboard();
      }
    } catch (err) {
      appStore.notify('error', `Échec ${t.label}`, formatBackendError(err));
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
        {officeStatus?.libreofficeAvailable ? 'Rust Natif + LibreOffice' : '100% Natif Rust'}
      </span>
    </div>

    <ToolGuideBanner toolId={tool.id} />

    <div class="panel conv-selector-card">
      <div class="dir-tabs">
        <button
          type="button"
          class="dir-tab"
          class:active={direction === 'from_pdf'}
          onclick={() => switchDirection('from_pdf')}
        >
          <ArrowLeftRight size={15} />
          PDF → Autres formats (17 cibles)
        </button>
        <button
          type="button"
          class="dir-tab"
          class:active={direction === 'to_pdf'}
          onclick={() => switchDirection('to_pdf')}
        >
          <ArrowLeftRight size={15} />
          Autres formats → PDF (13 sources)
        </button>
      </div>

      {#each groups as groupName}
        {@const items = targetsForDirection.filter((t) => t.group === groupName)}
        {#if items.length > 0}
          <div class="group-block">
            <div class="group-label">{groupName}</div>
            <div class="fmt-grid">
              {#each items as item}
                <button
                  type="button"
                  class="fmt-pill"
                  class:active={activeTarget.id === item.id}
                  onclick={() => selectTarget(item)}
                >
                  <div class="fmt-pill-top">
                    <span class="fmt-badge">{item.badge}</span>
                    <span class="fmt-tag">{item.native ? 'Rust' : 'Ghostscript'}</span>
                  </div>
                  <div class="fmt-name">{item.label}</div>
                  <div class="fmt-hint">{item.hint}</div>
                </button>
              {/each}
            </div>
          </div>
        {/if}
      {/each}
    </div>

    <div class="panel wb-card">
      <div class="selected-bar">
        <div>
          <strong>{activeTarget.label}</strong>
          <span> · Extensions acceptées : {activeTarget.inExts.map((e) => `.${e}`).join(', ')}</span>
        </div>
        <span class="badge {activeTarget.native ? 'badge-ready' : 'badge-missing'}">
          {activeTarget.native ? 'Natif Rust' : 'Requiert Ghostscript'}
        </span>
      </div>

      {#if activeTarget.kind === 'images_pdf'}
        <VisualOrderOrganizer
          mode="image"
          bind:files
          bind:items={orderedImgItems}
          extensions={activeTarget.inExts}
          label={`Glissez vos images (${activeTarget.inExts.join(', ').toUpperCase()}) pour les trier, nommer et prévisualiser la Page 1`}
          {pageMode}
          {marginPt}
          allowLabelEdit={true}
          allowRotate={true}
          onchanged={onFilesChanged}
        />
      {:else}
        <FilePickerList
          bind:files
          multiple={Boolean(activeTarget.multiple)}
          extensions={activeTarget.inExts}
          label={activeTarget.multiple
            ? `Sélectionnez une ou plusieurs images (${activeTarget.inExts.join(', ').toUpperCase()})`
            : `Sélectionnez votre fichier (${activeTarget.inExts.join(', ').toUpperCase()})`}
          onchanged={onFilesChanged}
        />
      {/if}

      {#if previewThumb && direction === 'from_pdf'}
        <div class="pdf-mini-pv">
          <img src={previewThumb} alt="Aperçu PDF" />
          <div class="mini-pv-info">
            <strong>Aperçu Page 1</strong>
            <span>{files[0]}</span>
          </div>
        </div>
      {/if}

      <div class="opt-grid">
        {#if activeTarget.kind === 'pdf_images'}
          <label class="field">
            <span>Résolution de rendu (DPI)</span>
            <select class="select" bind:value={dpi}>
              <option value={96}>96 DPI · Aperçu web rapide</option>
              <option value={150}>150 DPI · Équilibré (Recommandé)</option>
              <option value={220}>220 DPI · Haute netteté</option>
              <option value={300}>300 DPI · Qualité impression</option>
            </select>
          </label>
          <label class="field">
            <span>Pages (all ou 1-3, 5)</span>
            <input class="input" type="text" bind:value={pageSpec} />
          </label>
        {:else if activeTarget.kind === 'pdf_text'}
          <label class="field">
            <span>Pages (all ou 1-3, 5)</span>
            <input class="input" type="text" bind:value={pageSpec} />
          </label>
        {:else if activeTarget.kind === 'images_pdf'}
          <label class="field">
            <span>Mise en page PDF</span>
            <select class="select" bind:value={pageMode}>
              <option value="a4">A4 centré (recommandé)</option>
              <option value="letter">US Letter centré</option>
              <option value="fit">Taille exacte de chaque image</option>
            </select>
          </label>
          <label class="field">
            <span>Marge (points pt)</span>
            <input class="input tabular-nums" type="number" min="0" max="100" bind:value={marginPt} />
          </label>
        {:else if activeTarget.param === 'pdf_to_word'}
          <label class="field">
            <span>Mode de conversion Word</span>
            <select class="select" bind:value={officeEngine}>
              <option value="auto">Automatique (texte structuré natif)</option>
              <option value="native">Texte éditable (OOXML natif Rust)</option>
              <option value="visual">Fidélité visuelle exacte (pages rendues)</option>
              <option value="ocr">Document scanné (Tesseract OCR)</option>
              <option value="libreoffice">LibreOffice Headless (si installé)</option>
            </select>
          </label>
        {:else if activeTarget.kind === 'office' && activeTarget.param !== 'pdf_to_pdfa' && activeTarget.param !== 'pdf_to_epub' && activeTarget.param !== 'epub_to_pdf' && activeTarget.param !== 'json_to_pdf'}
          <label class="field">
            <span>Moteur de conversion</span>
            <select class="select" bind:value={officeEngine}>
              <option value="auto">Automatique (Natif Rust prioritaire)</option>
              <option value="native">Natif Rust (0 moteur externe)</option>
              <option value="libreoffice">LibreOffice Headless (si installé)</option>
            </select>
          </label>
        {/if}
      </div>

      {#if pdfEst}
        <div class="estimate-card">
          <div class="estimate-head">
            <span>Aperçu estimé avant conversion</span>
            <span class="tabular-nums">
              {fmtBytes(pdfEst.inputBytes)} → ~{fmtBytes(pdfEst.estimatedMinBytes)} – {fmtBytes(pdfEst.estimatedMaxBytes)}
            </span>
          </div>
          <div class="estimate-metrics">{pdfEst.summary}</div>
        </div>
      {:else if offEst}
        <div class="estimate-card">
          <div class="estimate-head">
            <span>Aperçu estimé avant conversion</span>
            <span class="tabular-nums">Source : {fmtBytes(offEst.inputBytes)}</span>
          </div>
          <div class="estimate-metrics">{offEst.detail}</div>
        </div>
      {/if}

      {#if canReplaceInPlace}
        <label class="replace-toggle" class:active={replaceOriginal}>
          <input type="checkbox" bind:checked={replaceOriginal} />
          <span>
            <strong>Remplacer le fichier d’origine directement</strong> (crée le fichier converti et supprime l’ancien après validation)
          </span>
        </label>
      {/if}

      <ActiveJobProgress toolId={activeTarget.kind === 'pdf_images' ? 'pdf.to_images' : activeTarget.kind === 'images_pdf' ? 'pdf.from_images' : 'pdf.convert'} />

      <div class="wb-actions">
        <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
          Annuler
        </button>
        <button type="button" class="btn btn-primary" disabled={busy || !files.length} onclick={runConversion}>
          <Play size={15} /> {busy ? 'Conversion en cours...' : `Convertir (${activeTarget.label})`}
        </button>
      </div>

      {#if resultMsg}
        <div class="result-banner">
          <CheckCircle2 size={16} />
          <div style="flex:1">
            <div>{resultMsg}</div>
            {#if engineUsed}
              <div class="engine-note">Moteur : <strong>{engineUsed}</strong>{notes ? ` — ${notes}` : ''}</div>
            {/if}
          </div>
          {#if lastOutputPath}
            <button type="button" class="btn btn-secondary btn-xs" onclick={() => api.revealInExplorer(lastOutputPath!)}>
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
    max-width: 1020px;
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
  .conv-selector-card {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .dir-tabs {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: 10px;
  }
  .dir-tab {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 11px 14px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text-secondary);
    font-weight: 600;
    font-size: 13px;
    cursor: pointer;
    transition: all 0.2s ease-out;
  }
  .dir-tab:hover {
    border-color: var(--accent);
    color: var(--text-primary);
  }
  .dir-tab.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
  }
  .group-block {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .group-label {
    font-size: 11.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }
  .fmt-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(175px, 1fr));
    gap: 9px;
  }
  .fmt-pill {
    text-align: left;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-soft);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 3px;
    transition: all 0.18s ease-out;
  }
  .fmt-pill:hover {
    border-color: var(--accent);
    transform: translateY(-1px);
  }
  .fmt-pill.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .fmt-pill-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .fmt-badge {
    font-size: 10.5px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--bg-card);
    color: var(--accent);
    border: 1px solid var(--border);
  }
  .fmt-tag {
    font-size: 10px;
    color: var(--text-muted);
  }
  .fmt-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }
  .fmt-hint {
    font-size: 11px;
    color: var(--text-secondary);
  }
  .wb-card {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .selected-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 13px;
    color: var(--text-secondary);
  }
  .selected-bar strong {
    color: var(--text-primary);
  }
  .pdf-mini-pv {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-soft);
  }
  .pdf-mini-pv img {
    width: 60px;
    height: 82px;
    object-fit: cover;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: #fff;
  }
  .mini-pv-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12px;
    color: var(--text-secondary);
    overflow: hidden;
  }
  .opt-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 14px;
    align-items: end;
  }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--text-secondary); }
  .wb-actions { display: flex; justify-content: flex-end; gap: 10px; }
  .result-banner {
    display: flex; align-items: center; gap: 10px; padding: 12px 14px;
    border-radius: var(--radius-sm); background: var(--success-soft); color: var(--success); font-size: 13px;
  }
  .engine-note { font-size: 11.5px; opacity: 0.9; margin-top: 2px; }
  .text-preview {
    margin: 0;
    max-height: 220px;
    overflow: auto;
    padding: 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-soft);
    font-size: 12px;
    white-space: pre-wrap;
  }
</style>
