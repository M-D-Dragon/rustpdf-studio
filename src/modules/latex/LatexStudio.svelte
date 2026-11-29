<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { EditorState } from '@codemirror/state';
  import { EditorView, lineNumbers, keymap } from '@codemirror/view';
  import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
  import { StreamLanguage, syntaxHighlighting, defaultHighlightStyle } from '@codemirror/language';
  import { stex } from '@codemirror/legacy-modes/mode/stex';
  import { oneDark } from '@codemirror/theme-one-dark';

  import { appStore } from '$lib/stores/app.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import {
    api,
    formatBackendError,
    type LatexCompileResult,
    type LatexEngineStatus,
    type LatexTemplate,
    type ProjectDetail,
  } from '$lib/services/tauri';
  import {
    ArrowLeft,
    Play,
    Save,
    History,
    Paperclip,
    Terminal,
    Eye,
    AlertTriangle,
    RotateCcw,
    Trash2,
  } from 'lucide-svelte';

  let editorHost = $state<HTMLDivElement | null>(null);
  let editorView: EditorView | null = null;

  let status = $state<LatexEngineStatus | null>(null);
  let templates = $state<LatexTemplate[]>([]);
  let selectedTemplateId = $state('article');
  let engine = $state('auto');
  let source = $state('');
  let compiling = $state(false);
  let compileResult = $state<LatexCompileResult | null>(null);
  let compiledPreviewUrl = $state<string | null>(null);
  let activeRightTab = $state<'preview' | 'pdf' | 'log' | 'versions'>('preview');

  let project = $state<ProjectDetail | null>(null);
  let projectTitle = $state('Document LaTeX');

  onMount(async () => {
    const [st, tpls] = await Promise.all([api.latexStatus(), api.latexTemplates()]);
    status = st;
    templates = tpls;
    const initial = tpls[0]?.source ?? '';
    source = initial;
    mountEditor(initial);
  });

  onDestroy(() => {
    editorView?.destroy();
  });

  function mountEditor(initialText: string) {
    if (!editorHost) return;
    editorView?.destroy();
    const state = EditorState.create({
      doc: initialText,
      extensions: [
        lineNumbers(),
        history(),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        StreamLanguage.define(stex),
        syntaxHighlighting(defaultHighlightStyle),
        oneDark,
        EditorView.lineWrapping,
        EditorView.updateListener.of((u) => {
          if (u.docChanged) {
            source = u.state.doc.toString();
          }
        }),
      ],
    });
    editorView = new EditorView({ state, parent: editorHost });
  }

  function applyTemplate(id: string) {
    selectedTemplateId = id;
    const tpl = templates.find((t) => t.id === id);
    if (!tpl) return;
    source = tpl.source;
    projectTitle = tpl.name;
    if (editorView) {
      editorView.dispatch({
        changes: { from: 0, to: editorView.state.doc.length, insert: tpl.source },
      });
    }
  }

  function escapeHtml(s: string): string {
    return s
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');
  }

  let previewHtml = $derived.by(() => {
    const clean = source
      .replace(/\\documentclass\[?[^\]]*\]?\{[^}]+\}/g, '')
      .replace(/\\usepackage(\[[^\]]*\])?\{[^}]+\}/g, '')
      .replace(/\\geometry\{[^}]+\}/g, '')
      .replace(/\\begin\{document\}|\\end\{document\}/g, '')
      .replace(/\\maketitle|\\tableofcontents|\\pagestyle\{[^}]+\}/g, '');

    const title = source.match(/\\title\{([^}]+)\}/)?.[1];
    const author = source.match(/\\author\{([^}]+)\}/)?.[1];

    const lines = clean.split('\n').map((raw) => {
      const l = raw.trim();
      if (!l || l.startsWith('%')) return '';
      if (l.startsWith('\\chapter')) {
        const m = l.match(/\\chapter\*?\{([^}]+)\}/);
        return m ? `<h2>${escapeHtml(m[1])}</h2>` : '';
      }
      if (l.startsWith('\\section')) {
        const m = l.match(/\\section\*?\{([^}]+)\}/);
        return m ? `<h3>${escapeHtml(m[1])}</h3>` : '';
      }
      if (l.startsWith('\\subsection')) {
        const m = l.match(/\\subsection\*?\{([^}]+)\}/);
        return m ? `<h4>${escapeHtml(m[1])}</h4>` : '';
      }
      if (l.startsWith('\\item')) {
        return `<li>${escapeHtml(l.replace(/^\\item\s*/, ''))}</li>`;
      }
      const stripped = l
        .replace(/\\textbf\{([^}]+)\}/g, '$1')
        .replace(/\\textit\{([^}]+)\}/g, '$1')
        .replace(/\\texttt\{([^}]+)\}/g, '$1')
        .replace(/\\[a-zA-Z]+\*?(\{[^}]*\})?/g, ' ')
        .trim();
      return stripped ? `<p>${escapeHtml(stripped)}</p>` : '';
    });

    const header = title
      ? `<div class="pv-title"><h1>${escapeHtml(title)}</h1>${author ? `<div class="pv-author">${escapeHtml(author)}</div>` : ''}</div>`
      : '';
    return header + lines.join('\n');
  });

  async function saveToProject(createVersion: boolean) {
    try {
      if (!project) {
        project = await api.projectCreate(projectTitle, 'latex', source);
      } else {
        project = await api.projectSave(
          project.id,
          projectTitle,
          source,
          createVersion,
          createVersion ? 'Snapshot LaTeX Studio' : undefined
        );
      }
      await appStore.refreshDashboard();
      appStore.notify('success', createVersion ? 'Version LaTeX enregistrée' : 'Projet sauvegardé');
    } catch (err) {
      appStore.notify('error', 'Sauvegarde échouée', formatBackendError(err));
    }
  }

  async function attachAsset() {
    if (!project) {
      await saveToProject(false);
    }
    if (!project) return;
    const chosen = await open({ multiple: false });
    if (typeof chosen !== 'string') return;
    try {
      project = await api.projectAddAsset(project.id, chosen);
      appStore.notify('success', 'Fichier joint au projet LaTeX');
    } catch (err) {
      appStore.notify('error', 'Ajout échoué', formatBackendError(err));
    }
  }

  async function removeAsset(filename: string) {
    if (!project) return;
    project = await api.projectRemoveAsset(project.id, filename);
  }

  async function restoreVersion(vid: number) {
    if (!project) return;
    project = await api.projectRestoreVersion(project.id, vid);
    source = project.contentText;
    if (editorView) {
      editorView.dispatch({
        changes: { from: 0, to: editorView.state.doc.length, insert: source },
      });
    }
    appStore.notify('success', 'Version restaurée dans l’éditeur');
  }

  async function compile() {
    const out = await save({
      defaultPath: `${projectTitle.toLowerCase().replace(/\s+/g, '_')}.pdf`,
      filters: [{ name: 'PDF', extensions: ['pdf'] }],
    });
    if (!out) return;
    compiling = true;
    try {
      const res = await api.latexCompile(source, out, engine, project?.id ?? null);
      compileResult = res;
      if (res.success) {
        if (res.outputPdfPath) {
          try {
            const pv = await api.pdfPreviewPage(res.outputPdfPath, 1, 120);
            compiledPreviewUrl = pv.dataUrl;
            activeRightTab = 'pdf';
          } catch {
            compiledPreviewUrl = null;
          }
        }
        appStore.notify('success', `PDF compilé (${res.engineUsed})`, res.outputPdfPath ?? '');
        await appStore.refreshDashboard();
      } else {
        activeRightTab = 'log';
        appStore.notify('error', 'Erreurs de compilation LaTeX', `${res.diagnostics.length} diagnostic(s)`);
      }
    } catch (err) {
      activeRightTab = 'log';
      appStore.notify('error', 'Compilation impossible', formatBackendError(err));
    } finally {
      compiling = false;
    }
  }
</script>

<div class="latex-studio animate-enter">
  <ToolGuideBanner toolId="latex.studio" />
  <div class="ls-toolbar">
    <div class="ls-left">
      <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
        <ArrowLeft size={15} /> Retour
      </button>
      <input class="input title-field" bind:value={projectTitle} aria-label="Titre du document" />
    </div>

    <div class="ls-controls">
      <select
        class="select tpl-select"
        value={selectedTemplateId}
        onchange={(e) => applyTemplate((e.target as HTMLSelectElement).value)}
      >
        {#each templates as t}
          <option value={t.id}>Modèle : {t.name} ({t.category})</option>
        {/each}
      </select>

      <select class="select eng-select" bind:value={engine}>
        <option value="auto">Moteur : Auto ({status?.preferred ?? 'aucun'})</option>
        <option value="tectonic">Tectonic</option>
        <option value="pdflatex">pdflatex</option>
        <option value="xelatex">xelatex</option>
      </select>

      <button type="button" class="btn btn-secondary" onclick={attachAsset}>
        <Paperclip size={14} /> Joindre ({project?.assets.length ?? 0})
      </button>
      <button type="button" class="btn btn-secondary" onclick={() => saveToProject(true)}>
        <Save size={14} /> Versionner
      </button>
      <button type="button" class="btn btn-primary" disabled={compiling} onclick={compile}>
        <Play size={14} /> {compiling ? 'Compilation...' : 'Compiler PDF'}
      </button>
    </div>
  </div>

  {#if status && !status.available}
    <div class="panel warn-bar">
      <AlertTriangle size={15} />
      <span>
        Aucun compilateur LaTeX détecté. L’éditeur syntaxique, les 12 modèles et l’aperçu fonctionnent ;
        pour produire un PDF, installez <code>{status.installHint}</code>.
      </span>
    </div>
  {/if}

  <div class="ls-split">
    <div class="panel editor-pane">
      <div class="pane-head">
        <span>Éditeur LaTeX (mode sécurisé : <code>-no-shell-escape</code>)</span>
        {#if project?.assets.length}
          <div class="asset-chips">
            {#each project.assets as a}
              <span class="asset-chip font-mono">
                {a.filename}
                <button type="button" onclick={() => removeAsset(a.filename)} title="Retirer">
                  <Trash2 size={11} />
                </button>
              </span>
            {/each}
          </div>
        {/if}
      </div>
      <div class="cm-host" bind:this={editorHost}></div>
    </div>

    <div class="panel right-pane">
      <div class="tab-bar">
        <button
          type="button"
          class:active={activeRightTab === 'preview'}
          onclick={() => (activeRightTab = 'preview')}
        >
          <Eye size={14} /> Aperçu live
        </button>
        {#if compiledPreviewUrl}
          <button
            type="button"
            class:active={activeRightTab === 'pdf'}
            onclick={() => (activeRightTab = 'pdf')}
          >
            PDF compilé
          </button>
        {/if}
        <button
          type="button"
          class:active={activeRightTab === 'log'}
          onclick={() => (activeRightTab = 'log')}
        >
          <Terminal size={14} /> Journal ({compileResult?.diagnostics.length ?? 0})
        </button>
        <button
          type="button"
          class:active={activeRightTab === 'versions'}
          onclick={() => (activeRightTab = 'versions')}
        >
          <History size={14} /> Versions ({project?.versions.length ?? 0})
        </button>
      </div>

      <div class="right-body">
        {#if activeRightTab === 'preview'}
          <div class="paper-preview">
            {@html previewHtml}
          </div>
        {:else if activeRightTab === 'pdf' && compiledPreviewUrl}
          <div class="pdf-preview-box">
            <img src={compiledPreviewUrl} alt="Aperçu PDF compilé" />
          </div>
        {:else if activeRightTab === 'log'}
          {#if !compileResult}
            <div class="muted-pad">Aucune compilation exécutée dans cette session.</div>
          {:else}
            {#if compileResult.diagnostics.length > 0}
              <div class="diag-list">
                {#each compileResult.diagnostics as d}
                  <div class="diag-row diag-{d.severity}">
                    <strong class="tabular-nums">{d.line ? `L.${d.line}` : d.severity}</strong>
                    <span>{d.message}</span>
                  </div>
                {/each}
              </div>
            {/if}
            <pre class="log-pre font-mono">{compileResult.log || 'Journal vide.'}</pre>
          {/if}
        {:else}
          {#if !project?.versions.length}
            <div class="muted-pad">Cliquez sur « Versionner » pour enregistrer un instantané SQLite.</div>
          {:else}
            <div class="ver-list">
              {#each project.versions as v}
                <div class="ver-row">
                  <div>
                    <strong>v{v.versionNumber}</strong> — {v.note}
                    <div class="ver-date tabular-nums">{v.createdAt.slice(0, 19).replace('T', ' ')}</div>
                  </div>
                  <button type="button" class="btn btn-secondary btn-xs" onclick={() => restoreVersion(v.id)}>
                    <RotateCcw size={12} /> Restaurer
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .latex-studio {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: calc(100vh - 130px);
    min-height: 540px;
  }
  .ls-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }
  .ls-left, .ls-controls {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .title-field { width: 210px; font-weight: 600; }
  .tpl-select { width: 220px; }
  .eng-select { width: 175px; }
  .warn-bar {
    display: flex; align-items: center; gap: 10px; padding: 10px 14px;
    font-size: 12.5px; color: var(--warning);
  }
  .ls-split {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1.15fr 1fr;
    gap: 14px;
  }
  .editor-pane, .right-pane {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }
  .pane-head {
    padding: 10px 14px;
    border-bottom: 1px solid var(--border-subtle);
    font-size: 12px;
    color: var(--text-secondary);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .asset-chips { display: flex; gap: 6px; flex-wrap: wrap; }
  .asset-chip {
    display: inline-flex; align-items: center; gap: 5px; padding: 2px 7px;
    border-radius: 4px; background: var(--bg-elevated); font-size: 11px;
  }
  .cm-host { flex: 1; min-height: 0; overflow: auto; }
  .cm-host :global(.cm-editor) { height: 100%; font-family: var(--font-mono); font-size: 13px; }
  .tab-bar {
    display: flex;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .tab-bar button {
    display: inline-flex; align-items: center; gap: 6px; padding: 10px 14px;
    font-size: 12.5px; font-weight: 500; color: var(--text-secondary);
    border-bottom: 2px solid transparent;
  }
  .tab-bar button.active {
    color: var(--accent);
    border-bottom-color: var(--accent);
  }
  .right-body { flex: 1; min-height: 0; overflow-y: auto; padding: 14px; }
  .paper-preview {
    background: #ffffff;
    color: #1a1d24;
    padding: 28px 32px;
    border-radius: var(--radius-sm);
    min-height: 100%;
    font-family: Georgia, serif;
    line-height: 1.6;
  }
  .paper-preview :global(.pv-title) { text-align: center; margin-bottom: 20px; border-bottom: 1px solid #e5e7eb; padding-bottom: 12px; }
  .paper-preview :global(h1) { font-size: 20px; margin: 0 0 6px; font-family: Georgia, serif; }
  .paper-preview :global(h2), .paper-preview :global(h3) { font-family: Georgia, serif; margin: 16px 0 6px; }
  .pdf-preview-box { display: flex; justify-content: center; background: #fff; padding: 12px; border-radius: var(--radius-sm); }
  .pdf-preview-box img { max-width: 100%; height: auto; box-shadow: 0 2px 10px rgba(0,0,0,0.12); }
  .diag-list { display: flex; flex-direction: column; gap: 6px; margin-bottom: 12px; }
  .diag-row { padding: 8px 10px; border-radius: 4px; font-size: 12px; display: flex; gap: 10px; }
  .diag-error { background: var(--danger-soft); color: var(--danger); }
  .diag-warning { background: var(--warning-soft); color: var(--warning); }
  .log-pre { margin: 0; font-size: 11.5px; white-space: pre-wrap; color: var(--text-secondary); }
  .ver-list { display: flex; flex-direction: column; gap: 8px; }
  .ver-row { display: flex; align-items: center; justify-content: space-between; padding: 10px; border-radius: var(--radius-sm); background: var(--bg-elevated); font-size: 12.5px; }
  .ver-date { font-size: 11px; color: var(--text-muted); }
  .muted-pad { padding: 24px; color: var(--text-muted); text-align: center; font-size: 13px; }
  .btn-xs { min-height: 26px; padding: 0 8px; font-size: 11px; }
  @media (max-width: 980px) { .ls-split { grid-template-columns: 1fr; } }
</style>
