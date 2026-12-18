<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { EditorState } from '@codemirror/state';
  import { EditorView, lineNumbers, keymap } from '@codemirror/view';
  import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
  import { StreamLanguage, syntaxHighlighting, defaultHighlightStyle } from '@codemirror/language';
  import { stex } from '@codemirror/legacy-modes/mode/stex';
  import { oneDark } from '@codemirror/theme-one-dark';

  import { appStore } from '$lib/stores/app.svelte';
  import ToolGuideBanner from '$lib/components/ToolGuideBanner.svelte';
  import LatexLibraryView from './LatexLibraryView.svelte';
  import {
    api,
    formatBackendError,
    type LatexCompileResult,
    type LatexEngineStatus,
    type LatexProjectImageItem,
    type LatexTemplate,
    type ProjectDetail,
    type ProjectSummary,
  } from '$lib/services/tauri';
  import {
    ArrowLeft,
    BookOpen,
    Eye,
    FolderOpen,
    FolderPlus,
    History,
    ImagePlus,
    Paperclip,
    Play,
    Plus,
    RotateCcw,
    Save,
    Terminal,
    Trash2,
    AlertTriangle,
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
  let activeRightTab = $state<'preview' | 'pdf' | 'library' | 'log' | 'versions'>('preview');

  let projectsList = $state<ProjectSummary[]>([]);
  let project = $state<ProjectDetail | null>(null);
  let projectImages = $state<LatexProjectImageItem[]>([]);
  let projectTitle = $state('Document LaTeX');
  let showExplorer = $state(true);
  let draggingAsset = $state(false);

  async function refreshProjectImages() {
    if (!project) {
      projectImages = [];
      return;
    }
    try {
      projectImages = await api.latexProjectImages(project.id);
    } catch {
      projectImages = [];
    }
  }

  async function refreshProjectsList() {
    try {
      const all = await api.projectList();
      projectsList = all.filter((p) => p.kind === 'latex');
    } catch {
      projectsList = [];
    }
  }

  async function addFilesToProject(paths: string[]) {
    if (!paths.length) return;
    if (!project) {
      await saveToProject(false);
    }
    if (!project) return;
    let added = 0;
    for (const p of paths) {
      try {
        project = await api.projectAddAsset(project.id, p);
        added += 1;
      } catch (err) {
        appStore.notify('error', 'Ajout échoué', formatBackendError(err));
      }
    }
    if (added > 0) {
      await refreshProjectImages();
      await refreshProjectsList();
      appStore.notify('success', `${added} fichier(s) ajouté(s) au projet`);
    }
  }

  onMount(() => {
    let unlistenDrop: (() => void) | null = null;
    void (async () => {
      const [st, tpls] = await Promise.all([api.latexStatus(), api.latexTemplates()]);
      status = st;
      templates = tpls;
      const initial = tpls[0]?.source ?? '';
      source = initial;
      mountEditor(initial);
      await refreshProjectsList();
    })();
    try {
      void getCurrentWebview()
        .onDragDropEvent((event) => {
          if (event.payload.type === 'enter' || event.payload.type === 'over') {
            draggingAsset = true;
          } else if (event.payload.type === 'leave') {
            draggingAsset = false;
          } else if (event.payload.type === 'drop') {
            draggingAsset = false;
            const ok = event.payload.paths.filter((p) => {
              const ext = p.split('.').pop()?.toLowerCase() ?? '';
              return ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff', 'gif', 'bib', 'sty', 'cls', 'tex'].includes(ext);
            });
            if (ok.length > 0) {
              void addFilesToProject(ok);
            }
          }
        })
        .then((fn) => {
          unlistenDrop = fn;
        });
    } catch {
      // Browser preview fallback
    }
    return () => {
      unlistenDrop?.();
    };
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

  function replaceEditorDoc(next: string) {
    source = next;
    if (editorView) {
      editorView.dispatch({
        changes: { from: 0, to: editorView.state.doc.length, insert: next },
      });
    }
  }

  function insertAtCursor(snippet: string) {
    if (!editorView) return;
    const sel = editorView.state.selection.main;
    editorView.dispatch({
      changes: { from: sel.from, to: sel.to, insert: `${snippet}\n` },
    });
    editorView.focus();
  }

  function insertPackageInPreamble(snippet: string) {
    if (source.includes(snippet)) {
      appStore.notify('info', 'Paquet déjà présent dans le document');
      return;
    }
    const beginIdx = source.indexOf('\\begin{document}');
    if (beginIdx >= 0 && editorView) {
      editorView.dispatch({
        changes: { from: beginIdx, to: beginIdx, insert: `${snippet}\n` },
      });
      appStore.notify('success', 'Paquet inséré dans le préambule', snippet);
    } else {
      insertAtCursor(snippet);
      appStore.notify('success', 'Paquet inséré');
    }
  }

  function applyTemplate(id: string) {
    selectedTemplateId = id;
    const tpl = templates.find((t) => t.id === id);
    if (!tpl) return;
    projectTitle = tpl.name;
    replaceEditorDoc(tpl.source);
  }

  async function createNewProject() {
    const title = `Projet LaTeX ${projectsList.length + 1}`;
    try {
      const created = await api.projectCreate(title, 'latex', source);
      project = created;
      projectTitle = created.name;
      await refreshProjectsList();
      await refreshProjectImages();
      appStore.notify('success', 'Nouveau projet LaTeX créé');
    } catch (e) {
      appStore.notify('error', 'Création échouée', formatBackendError(e));
    }
  }

  async function openProject(id: string) {
    try {
      const detail = await api.projectGet(id);
      project = detail;
      projectTitle = detail.name;
      replaceEditorDoc(detail.contentText);
      await refreshProjectImages();
    } catch (e) {
      appStore.notify('error', 'Ouverture impossible', formatBackendError(e));
    }
  }

  async function exportProjectFolder() {
    if (!project) {
      await saveToProject(false);
    }
    if (!project) return;
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir !== 'string') return;
    try {
      const folder = await api.latexExportFolder(project.id, dir, source);
      appStore.notify('success', 'Dossier exporté (main.tex + images/)', folder);
      void api.revealInExplorer(folder);
    } catch (e) {
      appStore.notify('error', 'Export échoué', formatBackendError(e));
    }
  }

  function escapeHtml(s: string): string {
    return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  }

  let previewHtml = $derived.by(() => {
    const imgByName = new Map<string, string>();
    for (const img of projectImages) {
      imgByName.set(img.filename.toLowerCase(), img.dataUrl);
      imgByName.set(img.includePath.toLowerCase(), img.dataUrl);
    }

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
      const inc = l.match(/\\includegraphics(?:\[[^\]]*\])?\{([^}]+)\}/);
      if (inc) {
        const refPath = inc[1].trim().toLowerCase();
        const base = refPath.split('/').pop() ?? refPath;
        const url = imgByName.get(refPath) ?? imgByName.get(base);
        if (url) {
          return `<figure class="pv-fig"><img src="${url}" alt="${escapeHtml(inc[1])}" /><figcaption>${escapeHtml(inc[1])}</figcaption></figure>`;
        }
        return `<div class="pv-fig-missing">Image référencée : <code>${escapeHtml(inc[1])}</code></div>`;
      }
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
      await refreshProjectsList();
      await appStore.refreshDashboard();
      appStore.notify('success', createVersion ? 'Version LaTeX enregistrée' : 'Projet sauvegardé');
    } catch (err) {
      appStore.notify('error', 'Sauvegarde échouée', formatBackendError(err));
    }
  }

  async function attachAsset() {
    const chosen = await open({
      multiple: true,
      filters: [
        {
          name: 'Images & fichiers LaTeX',
          extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff', 'gif', 'bib', 'sty', 'cls', 'tex'],
        },
      ],
    });
    if (!chosen) return;
    const list = Array.isArray(chosen) ? chosen : [chosen];
    await addFilesToProject(list);
  }

  async function removeAsset(filename: string) {
    if (!project) return;
    project = await api.projectRemoveAsset(project.id, filename);
    await refreshProjectImages();
  }

  async function restoreVersion(vid: number) {
    if (!project) return;
    project = await api.projectRestoreVersion(project.id, vid);
    replaceEditorDoc(project.contentText);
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

  function fmtSize(b: number): string {
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} Ko`;
    return `${(b / (1024 * 1024)).toFixed(1)} Mo`;
  }
</script>

<div class="latex-studio animate-enter">
  <ToolGuideBanner toolId="latex.studio" />
  <div class="ls-toolbar">
    <div class="ls-left">
      <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
        <ArrowLeft size={15} /> Retour
      </button>
      <button
        type="button"
        class="btn btn-secondary"
        onclick={() => (showExplorer = !showExplorer)}
        title="Afficher / masquer l'explorateur de projet"
      >
        <FolderOpen size={14} /> Projets &amp; Images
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

      <button
        type="button"
        class="btn btn-secondary"
        onclick={() => (activeRightTab = 'library')}
      >
        <BookOpen size={14} /> Bibliothèque (Mo)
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
        Aucun compilateur LaTeX détecté. L’éditeur, la gestion de projets/images, les 12 modèles et la bibliothèque fonctionnent ;
        pour produire un PDF, installez <code>{status.installHint}</code>.
      </span>
    </div>
  {/if}

  <div class="ls-workspace" class:with-explorer={showExplorer}>
    {#if showExplorer}
      <aside class="panel explorer-pane" class:drop-active={draggingAsset}>
        <div class="exp-sec">
          <div class="exp-head">
            <strong>Projets LaTeX</strong>
            <button type="button" class="mini-btn" title="Nouveau projet" onclick={createNewProject}>
              <FolderPlus size={14} />
            </button>
          </div>
          {#if projectsList.length === 0}
            <p class="exp-empty">Cliquez sur « Versionner » ou « + » pour créer un dossier projet.</p>
          {:else}
            <div class="proj-list">
              {#each projectsList as p (p.id)}
                <button
                  type="button"
                  class="proj-item"
                  class:active={project?.id === p.id}
                  onclick={() => openProject(p.id)}
                >
                  <span>{p.name}</span>
                  <small class="tabular-nums">{p.assetCount} fich.</small>
                </button>
              {/each}
            </div>
          {/if}
        </div>

        <div class="exp-sec exp-grow">
          <div class="exp-head">
            <strong>Dossier <code>images/</code></strong>
            <button type="button" class="mini-btn" title="Ajouter images / .bib" onclick={attachAsset}>
              <ImagePlus size={14} />
            </button>
          </div>
          <p class="exp-hint">Glissez vos images (PNG/JPG/WebP) ici ou cliquez sur « + ».</p>

          {#if projectImages.length > 0}
            <div class="img-grid">
              {#each projectImages as img (img.filename)}
                <div class="img-tile">
                  <img src={img.dataUrl} alt={img.filename} />
                  <div class="img-meta">
                    <span class="img-name" title={img.filename}>{img.filename}</span>
                    <small class="tabular-nums">{fmtSize(img.bytes)}</small>
                  </div>
                  <div class="img-btns">
                    <button
                      type="button"
                      class="btn btn-primary btn-xs"
                      onclick={() => insertAtCursor(img.snippet)}
                      title="Insérer \includegraphics"
                    >
                      <Plus size={11} /> Insérer
                    </button>
                    <button
                      type="button"
                      class="mini-btn danger"
                      onclick={() => removeAsset(img.filename)}
                      title="Supprimer"
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          {:else}
            <button type="button" class="exp-drop-btn" onclick={attachAsset}>
              <Paperclip size={15} /> Ajouter des images au projet
            </button>
          {/if}

          {#if project?.assets.length}
            <div class="other-assets">
              <span class="exp-subhead">Tous les fichiers joints ({project.assets.length})</span>
              {#each project.assets as a (a.filename)}
                <div class="asset-row">
                  <span class="font-mono">{a.filename}</span>
                  <button type="button" class="mini-btn danger" onclick={() => removeAsset(a.filename)}>
                    <Trash2 size={11} />
                  </button>
                </div>
              {/each}
            </div>
          {/if}

          {#if project}
            <button type="button" class="btn btn-secondary btn-xs exp-export" onclick={exportProjectFolder}>
              <FolderOpen size={12} /> Exporter dossier (main.tex + images/)
            </button>
          {/if}
        </div>
      </aside>
    {/if}

    <div class="panel editor-pane">
      <div class="pane-head">
        <span><code>main.tex</code> (mode sécurisé : <code>-no-shell-escape</code>)</span>
        <span class="tabular-nums">{source.split('\n').length} ligne(s)</span>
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
          <Eye size={14} /> Aperçu
        </button>
        {#if compiledPreviewUrl}
          <button
            type="button"
            class:active={activeRightTab === 'pdf'}
            onclick={() => (activeRightTab = 'pdf')}
          >
            PDF
          </button>
        {/if}
        <button
          type="button"
          class:active={activeRightTab === 'library'}
          onclick={() => (activeRightTab = 'library')}
        >
          <BookOpen size={14} /> Bibliothèque
        </button>
        <button
          type="button"
          class:active={activeRightTab === 'log'}
          onclick={() => (activeRightTab = 'log')}
        >
          <Terminal size={14} /> Log ({compileResult?.diagnostics.length ?? 0})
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
        {:else if activeRightTab === 'library'}
          <LatexLibraryView onInsertSnippet={insertPackageInPreamble} />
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
    height: calc(100vh - 120px);
    min-height: 580px;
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
  .title-field { width: 190px; font-weight: 600; }
  .tpl-select { width: 205px; }
  .eng-select { width: 165px; }
  .warn-bar {
    display: flex; align-items: center; gap: 10px; padding: 10px 14px;
    font-size: 12.5px; color: var(--warning);
  }
  .ls-workspace {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1.1fr 1fr;
    gap: 12px;
  }
  .ls-workspace.with-explorer {
    grid-template-columns: 245px 1.05fr 1fr;
  }
  .explorer-pane, .editor-pane, .right-pane {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }
  .explorer-pane {
    padding: 12px;
    gap: 14px;
    overflow-y: auto;
  }
  .explorer-pane.drop-active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent-soft) 50%, var(--bg-card));
  }
  .exp-sec { display: flex; flex-direction: column; gap: 8px; }
  .exp-grow { flex: 1; }
  .exp-head { display: flex; align-items: center; justify-content: space-between; font-size: 12.5px; }
  .exp-empty, .exp-hint { margin: 0; font-size: 11px; color: var(--text-muted); line-height: 1.35; }
  .proj-list { display: flex; flex-direction: column; gap: 4px; }
  .proj-item {
    display: flex; align-items: center; justify-content: space-between; gap: 6px;
    padding: 7px 9px; border-radius: var(--radius-sm);
    background: var(--bg-elevated); font-size: 12px; text-align: left;
    border: 1px solid transparent;
  }
  .proj-item.active { border-color: var(--accent); background: var(--accent-soft); color: var(--accent); }
  .proj-item small { color: var(--text-muted); font-size: 10.5px; }
  .img-grid { display: flex; flex-direction: column; gap: 8px; }
  .img-tile {
    padding: 8px; border-radius: var(--radius-sm);
    background: var(--bg-elevated); border: 1px solid var(--border-subtle);
    display: flex; flex-direction: column; gap: 6px;
  }
  .img-tile img { width: 100%; height: 92px; object-fit: cover; border-radius: 4px; background: var(--bg-input); }
  .img-meta { display: flex; justify-content: space-between; align-items: center; gap: 6px; font-size: 11px; }
  .img-name { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .img-btns { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
  .exp-drop-btn {
    padding: 12px 10px; border-radius: var(--radius-sm);
    border: 1px dashed var(--border-strong); background: var(--bg-elevated);
    font-size: 11.5px; color: var(--text-secondary);
    display: inline-flex; align-items: center; justify-content: center; gap: 6px;
  }
  .exp-drop-btn:hover { border-color: var(--accent); color: var(--accent); }
  .other-assets { display: flex; flex-direction: column; gap: 4px; margin-top: 4px; }
  .exp-subhead { font-size: 10.5px; font-weight: 700; color: var(--text-muted); text-transform: uppercase; }
  .asset-row {
    display: flex; align-items: center; justify-content: space-between; gap: 6px;
    padding: 4px 6px; border-radius: 4px; background: var(--bg-elevated); font-size: 11px;
  }
  .exp-export { margin-top: auto; width: 100%; justify-content: center; }
  .mini-btn {
    width: 24px; height: 24px; display: grid; place-items: center;
    border-radius: 4px; color: var(--text-secondary);
  }
  .mini-btn:hover { background: var(--bg-card-hover); color: var(--text-primary); }
  .mini-btn.danger:hover { color: var(--danger); }
  .pane-head {
    padding: 9px 14px; border-bottom: 1px solid var(--border-subtle);
    font-size: 12px; color: var(--text-secondary);
    display: flex; align-items: center; justify-content: space-between; gap: 8px;
  }
  .cm-host { flex: 1; min-height: 0; overflow: auto; }
  .cm-host :global(.cm-editor) { height: 100%; font-family: var(--font-mono); font-size: 13px; }
  .tab-bar {
    display: flex; flex-wrap: wrap;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .tab-bar button {
    display: inline-flex; align-items: center; gap: 6px; padding: 9px 12px;
    font-size: 12px; font-weight: 500; color: var(--text-secondary);
    border-bottom: 2px solid transparent;
  }
  .tab-bar button.active { color: var(--accent); border-bottom-color: var(--accent); }
  .right-body { flex: 1; min-height: 0; overflow-y: auto; padding: 14px; }
  .paper-preview {
    background: #ffffff; color: #1a1d24; padding: 26px 30px;
    border-radius: var(--radius-sm); min-height: 100%;
    font-family: Georgia, serif; line-height: 1.6;
  }
  .paper-preview :global(.pv-title) { text-align: center; margin-bottom: 20px; border-bottom: 1px solid #e5e7eb; padding-bottom: 12px; }
  .paper-preview :global(.pv-fig) { margin: 14px 0; text-align: center; }
  .paper-preview :global(.pv-fig img) { max-width: 85%; border-radius: 4px; box-shadow: 0 2px 10px rgba(0,0,0,0.12); }
  .paper-preview :global(.pv-fig figcaption) { font-size: 11px; color: #64748b; margin-top: 4px; }
  .paper-preview :global(.pv-fig-missing) { margin: 10px 0; padding: 8px 10px; background: #f1f5f9; border-radius: 4px; font-size: 12px; }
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
  @media (max-width: 1120px) {
    .ls-workspace.with-explorer { grid-template-columns: 1fr; }
    .ls-workspace { grid-template-columns: 1fr; }
  }
</style>
