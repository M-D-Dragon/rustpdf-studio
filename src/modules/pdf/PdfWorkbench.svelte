<script lang="ts">
  import { untrack } from 'svelte';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import {
    api,
    formatBackendError,
    type FauxRedactionReport,
    type PdfCompareReport,
    type PdfEstimate,
    type PdfInspection,
    type PdfMetadata,
    type PdfSpaceAuditReport,
  } from '$lib/services/tauri';
  import FilePickerList from '$lib/components/FilePickerList.svelte';
  import VisualOrderOrganizer, {
    type OrganizedMediaItem,
  } from '$lib/components/VisualOrderOrganizer.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import SizeDeltaBanner from '$lib/components/SizeDeltaBanner.svelte';
  import {
    ArrowLeft,
    Play,
    CheckCircle2,
    RotateCw,
    Trash2,
    FolderOpen,
    ShieldAlert,
  } from 'lucide-svelte';

  let tool = $derived(appStore.activeToolDescriptor);
  let files = $state<string[]>([]);
  let orderedItems = $state<OrganizedMediaItem[]>([]);
  let customOutputName = $state('');
  let busy = $state(false);
  let resultText = $state<string | null>(null);
  let lastOutputPath = $state<string | null>(null);
  let previewText = $state<string | null>(null);
  let compareReport = $state<PdfCompareReport | null>(null);
  let replaceOriginal = $state(false);
  let estimate = $state<PdfEstimate | null>(null);
  let lastCompressReport = $state<{
    outputPath: string;
    originalBytes: number;
    compressedBytes: number;
    savedPercent: number;
    prunedObjects: number;
    optimizedImages: number;
    dedupedObjects: number;
    monochromeConverted: number;
    engineUsed: string;
  } | null>(null);
  let pdfCompressLevel = $state<'recommended' | 'extreme' | 'low'>('recommended');
  let pdfCompressEngine = $state<'auto' | 'native' | 'ghostscript'>('auto');
  let spaceAudit = $state<PdfSpaceAuditReport | null>(null);
  let fauxRedactionAudit = $state<FauxRedactionReport | null>(null);

  const auditColors: Record<string, string> = {
    images: '#ea580c',
    fonts: '#0ea5e9',
    content: '#10b981',
    forms: '#8b5cf6',
    metadata: '#f59e0b',
    annots: '#ec4899',
    overhead: '#64748b',
  };

  interface CompressModeCard {
    id: 'extreme' | 'recommended' | 'low';
    title: string;
    badge: string;
    subtitle: string;
    spec: string;
  }

  const iloveCompressModes: CompressModeCard[] = [
    {
      id: 'extreme',
      title: 'Hyper-compression',
      badge: 'Taille min.',
      subtitle: 'Moins de qualité, haute compression',
      spec: '72 DPI · N&B 1-bit · Purge complète',
    },
    {
      id: 'recommended',
      title: 'Compression recommandée',
      badge: 'Défaut iLovePDF',
      subtitle: 'Bonne qualité, bonne compression',
      spec: '150 DPI · Déduplication SHA-256 · ObjStm',
    },
    {
      id: 'low',
      title: 'Basse compression',
      badge: 'Haute qualité',
      subtitle: 'Haute qualité, moins compression',
      spec: '240 DPI · Impression & netteté préservée',
    },
  ];

  const RING_R = 34;
  const RING_C = 2 * Math.PI * RING_R;

  function ringDashOffset(pct: number): number {
    const clamped = Math.min(100, Math.max(0, pct));
    return RING_C * (1 - clamped / 100);
  }

  function defaultCompressedName(path: string): string {
    if (customOutputName.trim()) {
      const clean = customOutputName.trim();
      return clean.toLowerCase().endsWith('.pdf') ? clean : `${clean}.pdf`;
    }
    const base = path.split(/[\\/]/).pop() ?? 'document.pdf';
    const stem = base.replace(/\.pdf$/i, '') || 'document';
    return `${stem}_compresse.pdf`;
  }

  // Security options
  let secMode = $state<'protect' | 'unlock'>('protect');
  let userPassword = $state('');
  let ownerPassword = $state('');
  let unlockPassword = $state('');
  let allowPrint = $state(true);
  let allowCopy = $state(true);

  // Redaction options
  let redactTermsText = $state('');
  let redactMask = $state('[CENSURE]');
  let scrubHidden = $state(true);

  // Handwritten Signature options
  let signerName = $state('');
  let signReason = $state('Lu et approuvé');
  let signLocation = $state('');
  let signScope = $state<'last' | 'all'>('last');
  let signPosition = $state<'bottom_right' | 'bottom_left'>('bottom_right');
  let sigInkColor = $state('#0f172a');
  let sigCanvas = $state<HTMLCanvasElement | null>(null);
  let drawingSig = $state(false);
  let hasSignatureStroke = $state(false);

  function sigCtx(): CanvasRenderingContext2D | null {
    return sigCanvas ? sigCanvas.getContext('2d') : null;
  }

  function clearSigPad() {
    const ctx = sigCtx();
    if (ctx && sigCanvas) {
      ctx.clearRect(0, 0, sigCanvas.width, sigCanvas.height);
    }
    hasSignatureStroke = false;
  }

  function sigPoint(e: PointerEvent): { x: number; y: number } {
    const el = sigCanvas!;
    const rect = el.getBoundingClientRect();
    return {
      x: ((e.clientX - rect.left) * el.width) / Math.max(1, rect.width),
      y: ((e.clientY - rect.top) * el.height) / Math.max(1, rect.height),
    };
  }

  function onSigDown(e: PointerEvent) {
    const ctx = sigCtx();
    if (!ctx || !sigCanvas) return;
    sigCanvas.setPointerCapture(e.pointerId);
    const pt = sigPoint(e);
    ctx.strokeStyle = sigInkColor;
    ctx.lineWidth = 2.8;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.beginPath();
    ctx.moveTo(pt.x, pt.y);
    drawingSig = true;
    hasSignatureStroke = true;
  }

  function onSigMove(e: PointerEvent) {
    if (!drawingSig) return;
    const ctx = sigCtx();
    if (!ctx) return;
    const pt = sigPoint(e);
    ctx.lineTo(pt.x, pt.y);
    ctx.stroke();
  }

  function onSigUp() {
    drawingSig = false;
  }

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
      ? [
          'pdf.organize',
          'pdf.compress',
          'pdf.watermark',
          'pdf.metadata',
          'pdf.security',
          'pdf.redact',
          'pdf.sign',
        ].includes(tool.id) || (tool.id === 'pdf.from_images' && files.length === 1)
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
    lastCompressReport = null;
    previewText = null;
    previewImageUrl = null;
    pageThumbs = {};
    spaceAudit = null;
    fauxRedactionAudit = null;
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
        if (tool?.id === 'pdf.compress') {
          api.pdfAuditSpace(next[0]).then((r) => (spaceAudit = r)).catch(() => {});
        } else if (tool?.id === 'pdf.redact') {
          api
            .pdfAuditRedactions(next[0])
            .then((r) => (fauxRedactionAudit = r))
            .catch(() => {});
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
          const defName = customOutputName.trim()
            ? customOutputName.trim().endsWith('.pdf')
              ? customOutputName.trim()
              : `${customOutputName.trim()}.pdf`
            : 'fusion.pdf';
          const out = await pickOutputFile(defName, 'pdf');
          if (!out) break;
          const r = await api.pdfMerge(files, out);
          lastOutputPath = r.outputPath;
          resultText = `${r.pageCount} pages fusionnées → ${r.outputPath}`;
          break;
        }
        case 'pdf.compare': {
          if (files.length < 2) {
            appStore.notify('warning', 'Sélectionnez exactement 2 PDF à comparer');
            break;
          }
          compareReport = await api.pdfCompare(files[0], files[1]);
          resultText = compareReport.summary;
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
          if (files.length === 1) {
            const out = useReplace
              ? null
              : await pickOutputFile(defaultCompressedName(files[0]), 'pdf');
            if (!useReplace && !out) break;
            const r = await api.pdfCompress(
              files[0],
              out,
              useReplace,
              pdfCompressLevel,
              pdfCompressEngine
            );
            lastOutputPath = r.outputPath;
            lastCompressReport = {
              outputPath: r.outputPath,
              originalBytes: r.originalBytes,
              compressedBytes: r.compressedBytes,
              savedPercent: r.savedPercent,
              prunedObjects: r.prunedObjects,
              optimizedImages: r.optimizedImages ?? 0,
              dedupedObjects: r.dedupedObjects ?? 0,
              monochromeConverted: r.monochromeConverted ?? 0,
              engineUsed: r.engineUsed ?? 'Natif Rust + ObjStm',
            };
            resultText =
              r.savedPercent > 0
                ? `Votre PDF est désormais ${r.savedPercent}% plus petit (${fmtBytes(r.originalBytes)} → ${fmtBytes(r.compressedBytes)}) → ${r.outputPath}`
                : `PDF optimisé (${fmtBytes(r.compressedBytes)} — taille minimale atteinte) → ${r.outputPath}`;
          } else {
            const dir = useReplace ? null : await pickOutputDir();
            if (!useReplace && !dir) break;
            let origSum = 0;
            let compSum = 0;
            let prunedSum = 0;
            let imgSum = 0;
            let dedupSum = 0;
            let bwSum = 0;
            let lastOut = files[0];
            let engineLabel = 'Hybride Auto';
            for (const src of files) {
              const out = useReplace ? null : `${dir}\\${defaultCompressedName(src)}`;
              const r = await api.pdfCompress(
                src,
                out,
                useReplace,
                pdfCompressLevel,
                pdfCompressEngine
              );
              origSum += r.originalBytes;
              compSum += r.compressedBytes;
              prunedSum += r.prunedObjects;
              imgSum += r.optimizedImages ?? 0;
              dedupSum += r.dedupedObjects ?? 0;
              bwSum += r.monochromeConverted ?? 0;
              lastOut = r.outputPath;
              engineLabel = r.engineUsed ?? engineLabel;
            }
            const pct =
              origSum > 0 && compSum < origSum
                ? Math.round(((origSum - compSum) / origSum) * 1000) / 10
                : 0;
            lastOutputPath = dir ?? lastOut;
            lastCompressReport = {
              outputPath: lastOut,
              originalBytes: origSum,
              compressedBytes: compSum,
              savedPercent: pct,
              prunedObjects: prunedSum,
              optimizedImages: imgSum,
              dedupedObjects: dedupSum,
              monochromeConverted: bwSum,
              engineUsed: engineLabel,
            };
            resultText = `${files.length} PDF compressé(s) (${fmtBytes(origSum)} → ${fmtBytes(compSum)}, -${pct}%) → ${dir ?? 'remplacement sur place'}`;
          }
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
          const useReplace = replaceOriginal && canReplaceInPlace;
          const defName = customOutputName.trim()
            ? customOutputName.trim().endsWith('.pdf')
              ? customOutputName.trim()
              : `${customOutputName.trim()}.pdf`
            : 'images_ordonnees.pdf';
          const out = useReplace ? null : await pickOutputFile(defName, 'pdf');
          if (!useReplace && !out) break;
          const configs = orderedItems.map((it) => ({
            rotateDeg: it.rotateDeg,
            label: it.label.trim() ? it.label.trim() : null,
          }));
          const r = await api.imagesToPdf(files, out, pageMode, marginPt, useReplace, configs);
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
        case 'pdf.export_text': {
          const extMap: Record<string, string> = {
            html: 'html',
            md: 'md',
            json: 'json',
            rtf: 'rtf',
            csv: 'csv',
          };
          const ext = extMap[textExportFormat] ?? 'txt';
          const out = await pickOutputFile(`extraction.${ext}`, ext);
          if (!out) break;
          const res = await api.pdfExportText(files[0], out, textExportFormat, pageSpec);
          lastOutputPath = res.outputPath;
          resultText = `Export ${ext.toUpperCase()} (${res.outputBytes} octets) → ${res.outputPath}`;
          previewText = res.preview;
          break;
        }
        case 'pdf.extract_images': {
          const dir = await pickOutputDir();
          if (!dir) break;
          const list = await api.pdfExtractImages(files[0], dir);
          lastOutputPath = list[0] ?? dir;
          resultText = `${list.length} image(s) embarquée(s) extraite(s) vers ${dir}`;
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
        case 'pdf.redact': {
          const useReplace = replaceOriginal && canReplaceInPlace;
          const terms = redactTermsText
            .split(/\r?\n/)
            .map((t) => t.trim())
            .filter(Boolean);
          if (terms.length === 0 && !scrubHidden) {
            appStore.notify('warning', 'Indiquez au moins un mot à censurer ou activez la purge cachée');
            break;
          }
          const out = useReplace ? null : await pickOutputFile('censure.pdf', 'pdf');
          if (!useReplace && !out) break;
          const r = await api.pdfRedact(
            files[0],
            out,
            terms,
            redactMask,
            scrubHidden,
            useReplace
          );
          lastOutputPath = r.outputPath;
          resultText = `${r.termsRedacted} occurrence(s) censurée(s), ${r.hiddenItemsRemoved} élément(s) cachés purgés → ${r.outputPath}`;
          break;
        }
        case 'pdf.sign': {
          const useReplace = replaceOriginal && canReplaceInPlace;
          if (!signerName.trim()) {
            appStore.notify('warning', 'Saisissez le nom du signataire');
            break;
          }
          if (!hasSignatureStroke || !sigCanvas) {
            appStore.notify('warning', 'Dessinez votre signature dans le pavé blanc');
            break;
          }
          const out = useReplace ? null : await pickOutputFile('signe.pdf', 'pdf');
          if (!useReplace && !out) break;
          const signaturePngBase64 = sigCanvas.toDataURL('image/png');
          const r = await api.pdfSign(
            files[0],
            out,
            {
              signerName: signerName.trim(),
              reason: signReason.trim() || null,
              location: signLocation.trim() || null,
              pageScope: signScope,
              position: signPosition,
              signaturePngBase64,
            },
            useReplace
          );
          lastOutputPath = r.outputPath;
          resultText = `PDF signé avec empreinte SHA-256 (${fmtBytes(r.outputBytes)}) → ${r.outputPath}`;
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

  let prevToolId: string | undefined = undefined;
  $effect(() => {
    const id = tool?.id;
    if (id === prevToolId) return;
    prevToolId = id;
    untrack(() => {
      const seeded = appStore.consumePendingToolFiles();
      files = seeded && seeded.length > 0 ? seeded : [];
      orderedItems = [];
      customOutputName = '';
      resultText = null;
      lastOutputPath = null;
      lastCompressReport = null;
      previewText = null;
      compareReport = null;
      inspection = null;
      if (files.length > 0) {
        void onFilesChanged(files);
      }
    });
  });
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
      {#if tool.id === 'pdf.from_images' || tool.id === 'pdf.merge'}
        <VisualOrderOrganizer
          mode={tool.id === 'pdf.from_images' ? 'image' : 'pdf'}
          bind:files
          bind:items={orderedItems}
          extensions={tool.id === 'pdf.from_images' ? ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff'] : ['pdf']}
          label={tool.id === 'pdf.from_images'
            ? 'Glissez vos images (ex: 1 à 10) pour les trier, nommer et prévisualiser Page 1'
            : 'Glissez vos PDF pour prévisualiser la Page 1 et définir l’ordre de fusion'}
          {pageMode}
          {marginPt}
          allowLabelEdit={true}
          allowRotate={tool.id === 'pdf.from_images'}
          onchanged={(next) => onFilesChanged(next)}
        />
      {:else}
        <FilePickerList
          bind:files
          multiple={tool.id === 'pdf.compare' || tool.id === 'pdf.compress'}
          extensions={['pdf']}
          label={tool.id === 'pdf.compare'
            ? 'Sélectionner 2 PDF (PDF A puis PDF B)'
            : tool.id === 'pdf.compress'
              ? 'Sélectionner un ou plusieurs PDF à compresser'
              : 'Sélectionner un fichier PDF'}
          onchanged={onFilesChanged}
        />
      {/if}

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
      {:else if tool.id === 'pdf.compress'}
        <div class="ilove-section-head">
          <strong>Niveau de compression (style iLovePDF)</strong>
          <span>Moteur hybride PdfCraft (/ObjStm PDF 1.5) + Ghostscript sans gonflement</span>
        </div>
        <div class="ilove-cards" role="radiogroup" aria-label="Niveau de compression PDF">
          {#each iloveCompressModes as mode}
            <button
              type="button"
              class="ilove-card"
              class:active={pdfCompressLevel === mode.id}
              role="radio"
              aria-checked={pdfCompressLevel === mode.id}
              onclick={() => (pdfCompressLevel = mode.id)}
            >
              <div class="ilove-card-top">
                <span class="ilove-radio"><i></i></span>
                <span class="ilove-card-title">{mode.title}</span>
                <span class="ilove-pill" class:accent={mode.id === 'recommended'}>{mode.badge}</span>
              </div>
              <p class="ilove-card-sub">{mode.subtitle}</p>
              <span class="ilove-card-spec">{mode.spec}</span>
            </button>
          {/each}
        </div>
        <div class="opt-grid">
          <label class="field">
            <span>Moteur d’optimisation</span>
            <select class="select" bind:value={pdfCompressEngine}>
              <option value="auto">Hybride Auto (Natif Rust + Ghostscript → plus petit fichier)</option>
              <option value="native">Natif Rust pur (PdfCraft DPI + N&amp;B 1-bit + /ObjStm)</option>
              <option value="ghostscript">Ghostscript Pro (-dPDFSETTINGS + sous-ensembles polices)</option>
            </select>
          </label>
          <label class="field">
            <span>Nom personnalisé en sortie (optionnel)</span>
            <input
              class="input"
              type="text"
              placeholder="ex: dossier_allege.pdf"
              bind:value={customOutputName}
            />
          </label>
        </div>
        {#if spaceAudit && spaceAudit.categories.length > 0}
          <div class="audit-card">
            <div class="audit-head">
              <span>Audit d’espace PDF ({spaceAudit.pageCount} p. · {fmtBytes(spaceAudit.totalBytes)})</span>
              <span>Répartition par catégorie</span>
            </div>
            <div class="audit-bar" role="img" aria-label="Répartition de la taille du PDF">
              {#each spaceAudit.categories as cat}
                <div
                  class="audit-seg"
                  style="width:{Math.max(2, cat.percent)}%;background:{auditColors[cat.id] ?? '#64748b'}"
                  title="{cat.label} : {fmtBytes(cat.bytes)} ({cat.percent}%)"
                ></div>
              {/each}
            </div>
            <div class="audit-legend">
              {#each spaceAudit.categories as cat}
                <span class="audit-item">
                  <i style="background:{auditColors[cat.id] ?? '#64748b'}"></i>
                  <span>{cat.label}</span>
                  <strong class="tabular-nums">{fmtBytes(cat.bytes)} ({cat.percent}%)</strong>
                </span>
              {/each}
            </div>
          </div>
        {/if}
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
              <option value="jpg">JPEG (.jpg)</option>
              <option value="webp">WebP</option>
              <option value="tiff">TIFF (.tiff)</option>
              <option value="bmp">BMP (.bmp)</option>
              <option value="svg">SVG (.svg)</option>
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
            <span>Nom du PDF final</span>
            <input class="input" type="text" placeholder="images_ordonnees.pdf" bind:value={customOutputName} />
          </label>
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
      {:else if tool.id === 'pdf.merge'}
        <div class="opt-grid">
          <label class="field">
            <span>Nom du PDF fusionné</span>
            <input class="input" type="text" placeholder="fusion.pdf" bind:value={customOutputName} />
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
        </div>
      {:else if tool.id === 'pdf.export_text'}
        <div class="opt-grid">
          <label class="field">
            <span>Format d’export</span>
            <select class="select" bind:value={textExportFormat}>
              <option value="md">Markdown (.md)</option>
              <option value="txt">Texte brut (.txt)</option>
              <option value="html">HTML (.html)</option>
              <option value="json">JSON structuré (.json)</option>
              <option value="rtf">RTF Rich Text (.rtf)</option>
              <option value="csv">CSV tabulaire (.csv)</option>
            </select>
          </label>
          <label class="field">
            <span>Pages (all ou 1-3, 5)</span>
            <input class="input" type="text" bind:value={pageSpec} />
          </label>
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
      {:else if tool.id === 'pdf.redact'}
        <div class="opt-grid">
          <label class="field" style="grid-column: 1 / -1">
            <span>Mots, noms, e-mails ou références sensibles à supprimer physiquement (1 par ligne)</span>
            <textarea
              class="input redact-textarea font-mono"
              rows="4"
              placeholder={"Ex :\nJean Dupont\nFR76 3000 6000 0112 3456 7890 189\nconfidentiel@entreprise.fr"}
              bind:value={redactTermsText}
            ></textarea>
          </label>
          <label class="field">
            <span>Texte de remplacement</span>
            <input class="input" type="text" placeholder="[CENSURE]" bind:value={redactMask} />
          </label>
          <label class="check">
            <input type="checkbox" bind:checked={scrubHidden} />
            <span>Purger métadonnées, commentaires (/Annots), formulaires & scripts (/JS)</span>
          </label>
        </div>
        {#if fauxRedactionAudit}
          <div class="redaction-audit" class:warn={!fauxRedactionAudit.isClean}>
            <div class="ra-head">
              <ShieldAlert size={16} />
              <strong>Audit de sécurité anti-censures factices</strong>
              <span class="badge {fauxRedactionAudit.isClean ? 'badge-ready' : 'badge-missing'}">
                {fauxRedactionAudit.isClean ? 'Sain' : `${fauxRedactionAudit.totalFindings} alerte(s)`}
              </span>
            </div>
            <p class="ra-summary">{fauxRedactionAudit.summary}</p>
            {#if fauxRedactionAudit.findings.length > 0}
              <ul class="ra-list">
                {#each fauxRedactionAudit.findings.slice(0, 6) as f}
                  <li><strong>Page {f.page} · {f.label}</strong> — {f.detail}</li>
                {/each}
              </ul>
            {/if}
          </div>
        {/if}
      {:else if tool.id === 'pdf.sign'}
        <div class="opt-grid">
          <label class="field">
            <span>Nom du signataire</span>
            <input class="input" type="text" placeholder="Ex : Alice Martin" bind:value={signerName} />
          </label>
          <label class="field">
            <span>Mention / Motif (optionnel)</span>
            <input class="input" type="text" placeholder="Lu et approuvé" bind:value={signReason} />
          </label>
          <label class="field">
            <span>Lieu (optionnel)</span>
            <input class="input" type="text" placeholder="Paris" bind:value={signLocation} />
          </label>
          <label class="field">
            <span>Pages à signer</span>
            <select class="select" bind:value={signScope}>
              <option value="last">Dernière page uniquement</option>
              <option value="all">Toutes les pages</option>
            </select>
          </label>
          <label class="field">
            <span>Emplacement sur la page</span>
            <select class="select" bind:value={signPosition}>
              <option value="bottom_right">Bas droite</option>
              <option value="bottom_left">Bas gauche</option>
            </select>
          </label>
        </div>
        <div class="sig-pad-wrap">
          <div class="sig-bar">
            <span>Dessinez votre signature ci-dessous :</span>
            <div class="sig-tools">
              <label class="sig-color">
                Encre :
                <select class="select" bind:value={sigInkColor} style="width:auto;min-height:28px;padding:2px 8px">
                  <option value="#0f172a">Noir</option>
                  <option value="#1d4ed8">Bleu stylo</option>
                  <option value="#b91c1c">Rouge</option>
                </select>
              </label>
              <button type="button" class="btn btn-secondary btn-xs" onclick={clearSigPad}>
                Effacer
              </button>
            </div>
          </div>
          <canvas
            bind:this={sigCanvas}
            width="520"
            height="140"
            class="sig-canvas"
            onpointerdown={onSigDown}
            onpointermove={onSigMove}
            onpointerup={onSigUp}
            onpointerleave={onSigUp}
          ></canvas>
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
          {#if tool.id === 'pdf.compress' && estimate.inputBytes > 0}
            <SizeDeltaBanner
              beforeBytes={estimate.inputBytes}
              afterBytes={Math.round((estimate.estimatedMinBytes + estimate.estimatedMaxBytes) / 2)}
              label="Projection de compression PDF"
              isEstimate={true}
            />
          {/if}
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
        <button type="button" class="btn btn-primary" disabled={busy || !files.length} onclick={runTool}>
          <Play size={15} /> {busy ? 'Traitement en cours...' : 'Valider et exécuter'}
        </button>
      </div>

      {#if resultText}
        {#if lastCompressReport}
          <div class="ilove-result-card">
            <div class="ilove-ring-wrap" aria-label="Pourcentage économisé">
              <svg viewBox="0 0 84 84" class="ilove-ring">
                <circle class="ring-track" cx="42" cy="42" r={RING_R} />
                <circle
                  class="ring-fill"
                  cx="42"
                  cy="42"
                  r={RING_R}
                  stroke-dasharray={RING_C}
                  stroke-dashoffset={ringDashOffset(lastCompressReport.savedPercent)}
                />
              </svg>
              <div class="ilove-ring-text">
                <strong class="tabular-nums">{Math.round(lastCompressReport.savedPercent)}%</strong>
                <span>ÉCON.</span>
              </div>
            </div>
            <div class="ilove-result-body">
              <h3>
                {#if lastCompressReport.savedPercent > 0}
                  Votre PDF est désormais {lastCompressReport.savedPercent}% plus petit !
                {:else}
                  Ce PDF est déjà optimisé au maximum
                {/if}
              </h3>
              <p class="ilove-result-sub tabular-nums">
                <strong>{fmtBytes(lastCompressReport.originalBytes)}</strong>
                <span>→</span>
                <strong class="saved">{fmtBytes(lastCompressReport.compressedBytes)}</strong>
                <span class="ilove-engine-tag">{lastCompressReport.engineUsed}</span>
              </p>
              <div class="ilove-stats-row">
                <span>{lastCompressReport.optimizedImages} image(s) ré-échantillonnée(s)</span>
                <span>{lastCompressReport.monochromeConverted} scan(s) N&amp;B 1-bit</span>
                <span>{lastCompressReport.dedupedObjects} doublon(s) dédupliqué(s)</span>
                <span>{lastCompressReport.prunedObjects} objet(s) purgé(s)</span>
              </div>
              <div class="ilove-chain-row">
                <span class="chain-label">Continuer avec ce PDF vers :</span>
                <button
                  type="button"
                  class="btn btn-secondary btn-xs"
                  onclick={() =>
                    appStore.openToolWithFiles('pdf.merge', [lastCompressReport!.outputPath])}
                >
                  Fusionner
                </button>
                <button
                  type="button"
                  class="btn btn-secondary btn-xs"
                  onclick={() =>
                    appStore.openToolWithFiles('pdf.split', [lastCompressReport!.outputPath])}
                >
                  Diviser
                </button>
                <button
                  type="button"
                  class="btn btn-secondary btn-xs"
                  onclick={() =>
                    appStore.openToolWithFiles('pdf.watermark', [lastCompressReport!.outputPath])}
                >
                  Filigrane
                </button>
                <button
                  type="button"
                  class="btn btn-secondary btn-xs"
                  onclick={() =>
                    appStore.openToolWithFiles('pdf.security', [lastCompressReport!.outputPath])}
                >
                  Protéger AES
                </button>
                <button
                  type="button"
                  class="btn btn-secondary btn-xs"
                  onclick={() =>
                    appStore.openToolWithFiles('pdf.redact', [lastCompressReport!.outputPath])}
                >
                  Censurer
                </button>
                <button
                  type="button"
                  class="btn btn-secondary btn-xs"
                  onclick={() =>
                    appStore.openToolWithFiles('pdf.convert', [lastCompressReport!.outputPath])}
                >
                  Convertir
                </button>
              </div>
            </div>
          </div>
        {/if}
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

      {#if compareReport}
        <div class="compare-card">
          <div class="compare-head">
            <strong>Comparaison A ({compareReport.leftPages} p.) vs B ({compareReport.rightPages} p.)</strong>
            <span class="badge {compareReport.changedPages === 0 ? 'badge-ready' : 'badge-missing'}">
              Similarité {compareReport.overallSimilarityPct.toFixed(1)}%
            </span>
          </div>
          <div class="compare-pages">
            {#each compareReport.pages as pg}
              <div class="cp-row">
                <span class="tabular-nums"><strong>Page {pg.pageNum}</strong></span>
                <span class="cp-note">{pg.note}</span>
                <span class="tabular-nums font-mono">{pg.visualSimilarityPct.toFixed(1)}% visuel</span>
              </div>
            {/each}
          </div>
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
    grid-template-columns: repeat(auto-fit, minmax(225px, 1fr));
    gap: 14px;
    align-items: end;
  }

  .compare-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }
  .compare-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    font-size: 13px;
  }
  .compare-pages {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 240px;
    overflow-y: auto;
  }
  .cp-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    font-size: 12px;
  }
  .cp-note {
    flex: 1;
    color: var(--text-secondary);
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
    gap: 10px;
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

  .redact-textarea {
    min-height: 92px;
    resize: vertical;
    line-height: 1.45;
  }

  .sig-pad-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }

  .sig-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .sig-tools {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .sig-color {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
  }

  .sig-canvas {
    width: 100%;
    max-width: 520px;
    height: 140px;
    background: #ffffff;
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius-sm);
    cursor: crosshair;
    touch-action: none;
  }

  .audit-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
  }

  .audit-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .audit-bar {
    display: flex;
    width: 100%;
    height: 10px;
    border-radius: 999px;
    overflow: hidden;
    background: var(--bg-soft);
    gap: 2px;
  }

  .audit-seg {
    height: 100%;
    min-width: 4px;
  }

  .audit-legend {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 14px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .audit-item {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .audit-item i {
    display: inline-block;
    width: 9px;
    height: 9px;
    border-radius: 3px;
  }

  .redaction-audit {
    padding: 12px 14px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .redaction-audit.warn {
    border-color: rgba(245, 158, 11, 0.45);
    background: rgba(245, 158, 11, 0.08);
  }

  .ra-head {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--text-primary);
  }

  .ra-summary {
    margin: 0;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .ra-list {
    margin: 4px 0 0 18px;
    padding: 0;
    font-size: 11.5px;
    color: var(--text-secondary);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .ilove-section-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 8px;
    font-size: 13px;
  }
  .ilove-section-head span {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .ilove-cards {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }

  @media (max-width: 780px) {
    .ilove-cards {
      grid-template-columns: 1fr;
    }
  }

  .ilove-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 13px 14px;
    border-radius: var(--radius-md);
    border: 1.5px solid var(--border-subtle);
    background: var(--bg-elevated);
    text-align: left;
    transition: border-color var(--transition-fast), background var(--transition-fast), transform var(--transition-fast);
  }
  .ilove-card:hover {
    border-color: var(--accent);
    transform: translateY(-1px);
  }
  .ilove-card.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent-soft) 58%, var(--bg-elevated));
    box-shadow: 0 6px 20px rgba(234, 88, 12, 0.14);
  }

  .ilove-card-top {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ilove-radio {
    width: 16px;
    height: 16px;
    border-radius: 999px;
    border: 2px solid var(--border-strong, var(--text-secondary));
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }
  .ilove-card.active .ilove-radio {
    border-color: var(--accent);
  }
  .ilove-radio i {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: transparent;
  }
  .ilove-card.active .ilove-radio i {
    background: var(--accent);
  }

  .ilove-card-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--text-primary);
    flex: 1;
  }

  .ilove-pill {
    font-size: 10.5px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--bg-soft);
    color: var(--text-secondary);
  }
  .ilove-pill.accent {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .ilove-card-sub {
    margin: 0;
    font-size: 12px;
    color: var(--text-primary);
  }
  .ilove-card-spec {
    font-size: 11px;
    color: var(--text-secondary);
  }

  .ilove-result-card {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 16px 18px;
    border-radius: var(--radius-md);
    border: 1px solid rgba(16, 185, 129, 0.35);
    background: color-mix(in srgb, var(--success-soft) 50%, var(--bg-elevated));
    flex-wrap: wrap;
  }

  .ilove-ring-wrap {
    position: relative;
    width: 84px;
    height: 84px;
    flex-shrink: 0;
  }
  .ilove-ring {
    width: 84px;
    height: 84px;
    transform: rotate(-90deg);
  }
  .ring-track {
    fill: none;
    stroke: var(--bg-soft);
    stroke-width: 7;
  }
  .ring-fill {
    fill: none;
    stroke: var(--success, #10b981);
    stroke-width: 7;
    stroke-linecap: round;
    transition: stroke-dashoffset 0.55s ease-out;
  }
  .ilove-ring-text {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    line-height: 1.05;
  }
  .ilove-ring-text strong {
    font-size: 17px;
    color: var(--text-primary);
  }
  .ilove-ring-text span {
    font-size: 9px;
    letter-spacing: 0.06em;
    color: var(--text-secondary);
    font-weight: 700;
  }

  .ilove-result-body {
    flex: 1;
    min-width: 240px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .ilove-result-body h3 {
    margin: 0;
    font-size: 15px;
    color: var(--text-primary);
  }
  .ilove-result-sub {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 13px;
    color: var(--text-secondary);
  }
  .ilove-result-sub .saved {
    color: var(--success, #10b981);
  }
  .ilove-engine-tag {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--bg-soft);
    color: var(--text-secondary);
  }
  .ilove-stats-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }
  .ilove-chain-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 2px;
  }
  .chain-label {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-primary);
  }
</style>
