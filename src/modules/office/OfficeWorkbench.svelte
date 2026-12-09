<script lang="ts">
  import { onMount } from 'svelte';
  import { save } from '@tauri-apps/plugin-dialog';
  import { appStore } from '$lib/stores/app.svelte';
  import {
    api,
    formatBackendError,
    type OfficeEnginesStatus,
    type OfficeEstimate,
  } from '$lib/services/tauri';
  import FilePickerList from '$lib/components/FilePickerList.svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';
  import ActiveJobProgress from '$lib/components/ActiveJobProgress.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import { ArrowLeft, Play, CheckCircle2, AlertTriangle, FolderOpen } from 'lucide-svelte';

  let tool = $derived(appStore.activeToolDescriptor);
  let files = $state<string[]>([]);
  let status = $state<OfficeEnginesStatus | null>(null);
  let conversion = $state('csv_to_pdf');
  let engine = $state('auto');
  let replaceOriginal = $state(false);
  let estimate = $state<OfficeEstimate | null>(null);
  let busy = $state(false);
  let resultMsg = $state<string | null>(null);
  let lastOutputPath = $state<string | null>(null);
  let engineUsed = $state<string | null>(null);
  let notes = $state<string | null>(null);

  function fmtBytes(b: number): string {
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} Ko`;
    return `${(b / (1024 * 1024)).toFixed(1)} Mo`;
  }

  onMount(async () => {
    status = await api.officeGetStatus();
  });

  const conversionMeta: Record<string, { label: string; inExts: string[]; outExt: string }> = {
    csv_to_pdf: { label: 'CSV → PDF (Tableau natif Rust)', inExts: ['csv'], outExt: 'pdf' },
    pdf_to_csv: { label: 'PDF → CSV (Extraction native)', inExts: ['pdf'], outExt: 'csv' },
    md_to_pdf: { label: 'Markdown / Texte → PDF (Natif Rust)', inExts: ['md', 'txt'], outExt: 'pdf' },
    html_to_pdf: { label: 'HTML (.html/.htm) → PDF (Natif Rust)', inExts: ['html', 'htm'], outExt: 'pdf' },
    rtf_to_pdf: { label: 'RTF (.rtf) → PDF (Natif Rust)', inExts: ['rtf'], outExt: 'pdf' },
    epub_to_pdf: { label: 'EPUB (.epub) → PDF (Natif Rust)', inExts: ['epub'], outExt: 'pdf' },
    json_to_pdf: { label: 'JSON / XML / Log → PDF (Natif Rust)', inExts: ['json', 'xml', 'log'], outExt: 'pdf' },
    pdf_to_word: { label: 'PDF → Word (DOCX)', inExts: ['pdf'], outExt: 'docx' },
    word_to_pdf: { label: 'Word (DOCX/DOC/ODT) → PDF', inExts: ['docx', 'doc', 'odt'], outExt: 'pdf' },
    excel_to_pdf: { label: 'Excel (XLSX/ODS/XLS) → PDF', inExts: ['xlsx', 'ods', 'xls'], outExt: 'pdf' },
    ppt_to_pdf: { label: 'PowerPoint (PPTX/ODP/PPT) → PDF', inExts: ['pptx', 'odp', 'ppt'], outExt: 'pdf' },
    pdf_to_excel: { label: 'PDF → Excel (XLSX natif Rust)', inExts: ['pdf'], outExt: 'xlsx' },
    pdf_to_ppt: { label: 'PDF → PowerPoint (PPTX natif Rust)', inExts: ['pdf'], outExt: 'pptx' },
    pdf_to_epub: { label: 'PDF → EPUB (Ebook natif Rust)', inExts: ['pdf'], outExt: 'epub' },
    pdf_to_rtf: { label: 'PDF → RTF (Natif Rust)', inExts: ['pdf'], outExt: 'rtf' },
    pdf_to_json: { label: 'PDF → JSON structuré (Natif Rust)', inExts: ['pdf'], outExt: 'json' },
    pdf_to_html: { label: 'PDF → HTML (Natif Rust)', inExts: ['pdf'], outExt: 'html' },
    pdf_to_md: { label: 'PDF → Markdown (Natif Rust)', inExts: ['pdf'], outExt: 'md' },
    pdf_to_txt: { label: 'PDF → Texte brut (Natif Rust)', inExts: ['pdf'], outExt: 'txt' },
    pdf_to_pdfa: { label: 'PDF → PDF/A-2b (Ghostscript)', inExts: ['pdf'], outExt: 'pdf' },
  };

  let availableConversions = $derived.by(() => {
    switch (tool?.id) {
      case 'office.csv':
        return ['csv_to_pdf', 'pdf_to_csv'];
      case 'office.markdown':
        return ['md_to_pdf', 'html_to_pdf', 'rtf_to_pdf', 'epub_to_pdf', 'json_to_pdf'];
      case 'office.pdfa':
        return ['pdf_to_pdfa'];
      case 'office.suite':
        return [
          'pdf_to_word',
          'pdf_to_excel',
          'pdf_to_ppt',
          'pdf_to_epub',
          'pdf_to_rtf',
          'pdf_to_json',
          'pdf_to_html',
          'pdf_to_md',
          'pdf_to_txt',
          'word_to_pdf',
          'excel_to_pdf',
          'ppt_to_pdf',
          'html_to_pdf',
          'epub_to_pdf',
          'rtf_to_pdf',
          'json_to_pdf',
        ];
      default:
        return Object.keys(conversionMeta);
    }
  });

  $effect(() => {
    void tool?.id;
    files = [];
    resultMsg = null;
    lastOutputPath = null;
    const allowed = availableConversions;
    if (allowed.length > 0 && !allowed.includes(conversion)) {
      conversion = allowed[0];
    }
  });

  let meta = $derived(conversionMeta[conversion] ?? conversionMeta.csv_to_pdf);

  $effect(() => {
    const src = files[0];
    const conv = conversion;
    if (!src) {
      estimate = null;
      return;
    }
    let cancelled = false;
    api
      .officeEstimate(src, conv)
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

  async function run() {
    if (!files.length) return;
    let out: string | null = null;
    if (!replaceOriginal) {
      const picked = await save({
        defaultPath: `conversion.${meta.outExt}`,
        filters: [{ name: meta.outExt.toUpperCase(), extensions: [meta.outExt] }],
      });
      if (!picked) return;
      out = picked;
    }
    busy = true;
    resultMsg = null;
    lastOutputPath = null;
    engineUsed = null;
    notes = null;
    try {
      const res = await api.officeConvert(files[0], out, conversion, engine, replaceOriginal);
      lastOutputPath = res.outputPath;
      resultMsg = replaceOriginal
        ? `Fichier remplacé directement → ${res.outputPath} (${fmtBytes(res.outputBytes)})`
        : `${res.outputPath} (${fmtBytes(res.outputBytes)})`;
      engineUsed = res.engineUsed;
      notes = res.notes;
      appStore.notify('success', 'Conversion Office terminée', res.engineUsed);
      await appStore.refreshDashboard();
    } catch (err) {
      appStore.notify('error', 'Conversion impossible', formatBackendError(err));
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
      {#if status}
        <span class="badge {status.libreofficeAvailable || tool.id === 'office.csv' || tool.id === 'office.markdown' ? 'badge-ready' : 'badge-missing'}">
          {tool.id === 'office.csv' || tool.id === 'office.markdown'
            ? 'Moteur natif Rust'
            : status.libreofficeAvailable
              ? 'Rust + LibreOffice prêts'
              : 'Moteur natif Rust actif'}
        </span>
      {/if}
    </div>

    <ToolGuideBanner toolId={tool.id} />

    {#if tool.id === 'office.suite' && status && !status.libreofficeAvailable}
      <div class="panel info-banner">
        <AlertTriangle size={16} />
        <div>
          <strong>Mode 100% Natif Rust actif sans LibreOffice</strong> — PDF ↔ Word/Excel/PowerPoint/EPUB/RTF/HTML/JSON/CSV/MD fonctionnent nativement ;
          seuls les anciens formats binaires (<code>.doc</code>, <code>.xls</code>, <code>.ppt</code>) utilisent <code>soffice</code>.
        </div>
      </div>
    {/if}

    <div class="panel wb-card">
      <FilePickerList
        bind:files
        multiple={false}
        extensions={meta.inExts}
        label="Glissez votre fichier source"
      />

      <div class="opt-grid">
        {#if availableConversions.length > 1}
          <label class="field">
            <span>Sens de conversion</span>
            <select class="select" bind:value={conversion} onchange={() => (files = [])}>
              {#each availableConversions as key}
                <option value={key}>{conversionMeta[key].label}</option>
              {/each}
            </select>
          </label>
        {/if}

        {#if tool.id === 'office.suite' || tool.id === 'office.convert'}
          <label class="field">
            <span>Moteur / Mode</span>
            <select class="select" bind:value={engine}>
              <option value="auto">Automatique (selon disponibilité)</option>
              <option value="native">Mode modifiable — Moteur natif Rust</option>
              <option value="visual">Mode fidélité visuelle — Pages rendues (PDF → Word)</option>
              <option value="ocr">Mode OCR — Scans via Tesseract (PDF → Word)</option>
              <option value="libreoffice">LibreOffice Headless (fidélité bureautique)</option>
            </select>
          </label>
        {/if}
      </div>

      {#if estimate}
        <div class="estimate-card">
          <div class="estimate-head">
            <span>Aperçu estimé avant validation</span>
            <span class="tabular-nums">Source : {fmtBytes(estimate.inputBytes)}</span>
          </div>
          <div class="estimate-metrics">
            <span>{estimate.detail}</span>
          </div>
        </div>
      {/if}

      <label class="replace-toggle" class:active={replaceOriginal}>
        <input type="checkbox" bind:checked={replaceOriginal} />
        <span>
          <strong>Remplacer le fichier d’origine directement</strong> (supprime l’ancien fichier après création du nouveau fichier validé)
        </span>
      </label>

      <ActiveJobProgress toolId={tool.id} />

      <div class="wb-actions">
        <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
          Annuler
        </button>
        <button type="button" class="btn btn-primary" disabled={busy || !files.length} onclick={run}>
          <Play size={15} /> {busy ? 'Conversion en cours...' : 'Convertir'}
        </button>
      </div>

      {#if resultMsg}
        <div class="result-banner">
          <CheckCircle2 size={16} />
          <div style="flex:1">
            <div>{resultMsg}</div>
            <div class="engine-note">Moteur utilisé : <strong>{engineUsed}</strong>{notes ? ` — ${notes}` : ''}</div>
          </div>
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
    max-width: 960px;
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
  .info-banner {
    display: flex; align-items: center; gap: 12px; padding: 12px 16px; font-size: 13px; color: var(--warning);
  }
  .wb-card { padding: 20px; display: flex; flex-direction: column; gap: 16px; }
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
</style>
