<script lang="ts">
  import { onMount } from 'svelte';
  import { api, formatBackendError, type LatexLibraryReport, type LatexPackageInfo } from '$lib/services/tauri';
  import { appStore } from '$lib/stores/app.svelte';
  import {
    AlertTriangle,
    BookOpen,
    Check,
    Copy,
    Download,
    HardDrive,
    Plus,
    RefreshCw,
    Search,
    Trash2,
  } from 'lucide-svelte';

  let {
    onInsertSnippet,
  }: {
    onInsertSnippet?: (snippet: string) => void;
  } = $props();

  let report = $state<LatexLibraryReport | null>(null);
  let loading = $state(false);
  let busyPkg = $state<string | null>(null);
  let query = $state('');
  let activeCategory = $state('Toutes');
  let copiedName = $state<string | null>(null);

  let confirmAction = $state<{
    pkg: LatexPackageInfo;
    kind: 'install' | 'uninstall';
  } | null>(null);

  async function loadLibrary() {
    loading = true;
    try {
      report = await api.latexPackageLibrary();
    } catch (e) {
      appStore.notify('error', 'Bibliothèque LaTeX inaccessible', formatBackendError(e));
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadLibrary();
  });

  let categories = $derived.by(() => {
    const set = new Set<string>(['Toutes']);
    for (const p of report?.packages ?? []) {
      set.add(p.category);
    }
    return [...set];
  });

  let filteredPackages = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return (report?.packages ?? []).filter((p) => {
      if (activeCategory !== 'Toutes' && p.category !== activeCategory) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.description.toLowerCase().includes(q) ||
        p.category.toLowerCase().includes(q)
      );
    });
  });

  async function copySnippet(pkg: LatexPackageInfo) {
    try {
      await navigator.clipboard.writeText(pkg.snippet);
      copiedName = pkg.name;
      setTimeout(() => {
        if (copiedName === pkg.name) copiedName = null;
      }, 1800);
    } catch {
      appStore.notify('warning', 'Copie presse-papier refusée');
    }
  }

  async function executeConfirmedAction() {
    if (!confirmAction) return;
    const { pkg, kind } = confirmAction;
    confirmAction = null;
    busyPkg = pkg.name;
    try {
      const msg =
        kind === 'install'
          ? await api.latexInstallPackage(pkg.name)
          : await api.latexUninstallPackage(pkg.name);
      appStore.notify(
        'success',
        kind === 'install' ? 'Paquet installé' : 'Paquet supprimé',
        msg
      );
      await loadLibrary();
    } catch (e) {
      appStore.notify(
        'error',
        kind === 'install' ? 'Installation impossible' : 'Suppression impossible',
        formatBackendError(e)
      );
    } finally {
      busyPkg = null;
    }
  }

  function fmtMb(mb: number): string {
    if (mb < 1) return `${Math.round(mb * 1024)} Ko`;
    return `${mb.toFixed(1)} Mo`;
  }
</script>

<div class="lib-wrap">
  <div class="lib-head">
    <div>
      <h2><BookOpen size={17} /> Bibliothèque de paquets LaTeX</h2>
      <p class="lib-sub">
        Aperçus de rendu inspirés de CTAN, poids estimé en Mo, téléchargement et suppression avec confirmation.
      </p>
    </div>
    <button type="button" class="btn btn-secondary btn-xs" disabled={loading} onclick={loadLibrary}>
      <RefreshCw size={13} /> {loading ? 'Analyse...' : 'Analyser le PC'}
    </button>
  </div>

  {#if report}
    <div class="lib-stats">
      <div class="stat-pill">
        <span>Compilateur</span>
        <strong>{report.compilerName ?? 'Aucun (aperçu live)'}</strong>
      </div>
      <div class="stat-pill">
        <span>Gestionnaire</span>
        <strong>
          {report.packageManager === 'miktex'
            ? 'MiKTeX (mpm)'
            : report.packageManager === 'texlive'
              ? 'TeX Live (tlmgr)'
              : report.packageManager === 'tectonic'
                ? 'Tectonic (auto)'
                : 'Non détecté'}
        </strong>
      </div>
      <div class="stat-pill">
        <span>Paquets prêts</span>
        <strong class="tabular-nums">{report.installedCount} / {report.totalCount}</strong>
      </div>
      <div class="stat-pill">
        <span><HardDrive size={12} /> Cache Tectonic</span>
        <strong class="tabular-nums">{report.localCacheMb.toFixed(1)} Mo</strong>
      </div>
    </div>
  {/if}

  <div class="lib-filters">
    <div class="lib-search">
      <Search size={14} />
      <input
        type="text"
        bind:value={query}
        placeholder="Rechercher un paquet (tikz, pgfplots, amsmath, polyglossia, booktabs...)"
      />
    </div>
    <div class="cat-pills">
      {#each categories as cat}
        <button
          type="button"
          class="cat-pill"
          class:active={activeCategory === cat}
          onclick={() => (activeCategory = cat)}
        >
          {cat}
        </button>
      {/each}
    </div>
  </div>

  <div class="pkg-grid">
    {#each filteredPackages as pkg (pkg.name)}
      <article class="pkg-card">
        <div class="pkg-top">
          <div>
            <code class="pkg-name">{pkg.name}</code>
            <span class="pkg-cat">{pkg.category}</span>
          </div>
          <div class="pkg-badges">
            <span class="size-badge tabular-nums">{fmtMb(pkg.sizeMb)}</span>
            <span class="badge {pkg.installed ? 'badge-ready' : 'badge-planned'}">
              {pkg.installed ? 'Installé' : 'Disponible'}
            </span>
          </div>
        </div>

        <!-- Authentic CTAN-inspired offline rendered preview -->
        <div class="render-box" aria-label="Aperçu du rendu {pkg.name}">
          {#if pkg.name === 'tikz'}
            <svg viewBox="0 0 220 72" class="render-svg">
              <circle cx="48" cy="36" r="18" fill="#dbeafe" stroke="#2563eb" stroke-width="2" />
              <text x="48" y="40" text-anchor="middle" font-size="10" fill="#1e3a8a">A</text>
              <line x1="66" y1="36" x2="96" y2="36" stroke="#334155" stroke-width="1.8" />
              <polygon points="96,36 89,32 89,40" fill="#334155" />
              <rect x="98" y="18" width="44" height="36" rx="5" fill="#fef3c7" stroke="#d97706" stroke-width="2" />
              <text x="120" y="40" text-anchor="middle" font-size="10" fill="#92400e">B(x)</text>
              <line x1="142" y1="36" x2="168" y2="36" stroke="#334155" stroke-width="1.8" />
              <polygon points="168,36 161,32 161,40" fill="#334155" />
              <circle cx="186" cy="36" r="16" fill="#dcfce7" stroke="#16a34a" stroke-width="2" />
              <text x="186" y="40" text-anchor="middle" font-size="10" fill="#166534">C</text>
            </svg>
          {:else if pkg.name === 'pgfplots'}
            <svg viewBox="0 0 220 72" class="render-svg">
              <line x1="22" y1="58" x2="205" y2="58" stroke="#64748b" stroke-width="1" />
              <line x1="22" y1="10" x2="22" y2="58" stroke="#64748b" stroke-width="1" />
              <path d="M22,36 Q55,6 88,36 T154,36 T205,28" fill="none" stroke="#2563eb" stroke-width="2.2" />
              <path d="M22,16 Q55,46 88,52 T154,18 T205,40" fill="none" stroke="#dc2626" stroke-dasharray="4 3" stroke-width="1.8" />
              <text x="155" y="15" font-size="8.5" fill="#2563eb">sin(x)</text>
              <text x="155" y="53" font-size="8.5" fill="#dc2626">cos(x)</text>
            </svg>
          {:else if pkg.name === 'amsmath' || pkg.name === 'amssymb' || pkg.name === 'mathtools'}
            <div class="pv-math">f(x) = ∫<sub>−∞</sub><sup>+∞</sup> f̂(ξ) e<sup>2πiξx</sup> dξ</div>
          {:else if pkg.name === 'booktabs' || pkg.name === 'tabularx' || pkg.name === 'multirow'}
            <table class="pv-table">
              <thead><tr><th>Moteur</th><th>Temps</th><th>Sortie</th></tr></thead>
              <tbody>
                <tr><td>pdfLaTeX</td><td>Rapide</td><td>Vectoriel</td></tr>
                <tr><td>XeLaTeX</td><td>Moyen</td><td>Unicode</td></tr>
              </tbody>
            </table>
          {:else if pkg.name === 'tcolorbox'}
            <div class="pv-tcb">
              <div class="pv-tcb-head">Théorème · Remarque</div>
              <div class="pv-tcb-body">Encadré moderne personnalisable avec ombre et bordure.</div>
            </div>
          {:else if pkg.name === 'listings' || pkg.name === 'algorithm2e'}
            <div class="pv-code-render">
              <span class="kw">fn</span> main() &#123; println!(<span class="str">"LaTeX OK"</span>); &#125;
            </div>
          {:else if pkg.name === 'chemfig'}
            <svg viewBox="0 0 220 72" class="render-svg">
              <text x="110" y="39" text-anchor="middle" font-size="13" font-weight="700" fill="#0f172a">C</text>
              <line x1="110" y1="26" x2="110" y2="12" stroke="#0f172a" stroke-width="1.6" />
              <text x="110" y="10" text-anchor="middle" font-size="10" fill="#0f172a">H</text>
              <line x1="110" y1="43" x2="110" y2="57" stroke="#0f172a" stroke-width="1.6" />
              <text x="110" y="67" text-anchor="middle" font-size="10" fill="#0f172a">H</text>
              <line x1="100" y1="35" x2="80" y2="35" stroke="#0f172a" stroke-width="1.6" />
              <text x="72" y="39" text-anchor="middle" font-size="10" fill="#0f172a">H</text>
              <line x1="120" y1="35" x2="140" y2="35" stroke="#0f172a" stroke-width="1.6" />
              <text x="148" y="39" text-anchor="middle" font-size="10" fill="#0f172a">H</text>
            </svg>
          {:else if pkg.name === 'polyglossia' || pkg.name === 'babel' || pkg.name === 'fontspec'}
            <div class="pv-lang"><span>Français</span> · <span>English</span> · <span dir="rtl">العربية</span></div>
          {:else if pkg.name === 'siunitx'}
            <div class="pv-math">g = 9,81 m·s<sup>−2</sup> &nbsp;|&nbsp; c = 2,998 × 10<sup>8</sup> m/s</div>
          {:else if pkg.name === 'geometry' || pkg.name === 'fancyhdr'}
            <svg viewBox="0 0 220 72" class="render-svg">
              <rect x="70" y="6" width="80" height="60" fill="#fff" stroke="#94a3b8" stroke-width="1.4" />
              <line x1="78" y1="15" x2="142" y2="15" stroke="#e85d3f" stroke-width="1.4" />
              <rect x="80" y="21" width="60" height="30" fill="#f1f5f9" stroke="#cbd5e1" stroke-dasharray="3 2" />
              <text x="110" y="62" text-anchor="middle" font-size="7.5" fill="#64748b">— 1 —</text>
            </svg>
          {:else if pkg.name === 'xcolor'}
            <div class="pv-swatches">
              <i style="background:#e85d3f"></i>
              <i style="background:#2563eb"></i>
              <i style="background:#10b981"></i>
              <i style="background:#f59e0b"></i>
              <i style="background:#8b5cf6"></i>
            </div>
          {:else if pkg.name === 'subcaption' || pkg.name === 'graphicx' || pkg.name === 'svg' || pkg.name === 'float'}
            <div class="pv-subfigs">
              <div><span>(a)</span></div>
              <div><span>(b)</span></div>
            </div>
          {:else if pkg.name === 'hyperref'}
            <div class="pv-math" style="color:#2563eb;text-decoration:underline;font-size:12px;">
              § 2.1 Résultats &amp; lien externe ↗
            </div>
          {:else}
            <div class="pv-generic">{pkg.example.split('\n')[0]}</div>
          {/if}
        </div>

        <p class="pkg-desc">{pkg.description}</p>
        <pre class="pkg-code font-mono">{pkg.snippet}</pre>
        <div class="pkg-foot">
          <span class="pkg-note">{pkg.engineNote}</span>
          <div class="pkg-actions">
            {#if !pkg.installed}
              <button
                type="button"
                class="btn btn-secondary btn-xs"
                disabled={busyPkg !== null}
                onclick={() => (confirmAction = { pkg, kind: 'install' })}
              >
                <Download size={12} /> {busyPkg === pkg.name ? '...' : 'Télécharger'}
              </button>
            {:else}
              <button
                type="button"
                class="btn btn-secondary btn-xs danger-outline"
                disabled={busyPkg !== null}
                onclick={() => (confirmAction = { pkg, kind: 'uninstall' })}
                title="Supprimer ce paquet du PC"
              >
                <Trash2 size={12} />
              </button>
            {/if}
            <button type="button" class="btn btn-secondary btn-xs" onclick={() => copySnippet(pkg)}>
              {#if copiedName === pkg.name}
                <Check size={12} />
              {:else}
                <Copy size={12} />
              {/if}
            </button>
            {#if onInsertSnippet}
              <button
                type="button"
                class="btn btn-primary btn-xs"
                onclick={() => onInsertSnippet?.(pkg.snippet)}
              >
                <Plus size={12} /> Insérer
              </button>
            {/if}
          </div>
        </div>
      </article>
    {/each}
  </div>

  {#if confirmAction}
    <div class="modal-backdrop" role="dialog" aria-modal="true" aria-label="Confirmation paquet LaTeX">
      <div class="modal-card panel">
        <div class="modal-head">
          <span class="warn-circle"><AlertTriangle size={20} /></span>
          <div>
            <h3>
              {confirmAction.kind === 'install'
                ? `Télécharger et installer « ${confirmAction.pkg.name} » ?`
                : `Supprimer le paquet « ${confirmAction.pkg.name} » ?`}
            </h3>
            <p class="modal-sub">
              Poids estimé : <strong>{fmtMb(confirmAction.pkg.sizeMb)}</strong> · Gestionnaire :
              <strong>{report?.packageManager ?? 'auto'}</strong>
            </p>
          </div>
        </div>
        <div class="modal-warn">
          {#if confirmAction.kind === 'install'}
            Avertissement : cette action va télécharger et installer le paquet officiel
            <code>{confirmAction.pkg.name}</code> ({fmtMb(confirmAction.pkg.sizeMb)}) sur votre ordinateur via
            MiKTeX (<code>mpm</code>) ou TeX Live (<code>tlmgr</code>). Une connexion Internet est nécessaire.
          {:else}
            Avertissement : la suppression de <code>{confirmAction.pkg.name}</code> peut empêcher la compilation
            de vos documents LaTeX qui utilisent <code>{confirmAction.pkg.snippet}</code>.
          {/if}
        </div>
        <div class="modal-actions">
          <button type="button" class="btn btn-secondary" onclick={() => (confirmAction = null)}>
            Non, annuler
          </button>
          <button
            type="button"
            class="btn btn-primary"
            class:danger-solid={confirmAction.kind === 'uninstall'}
            onclick={executeConfirmedAction}
          >
            {confirmAction.kind === 'install' ? 'Oui, télécharger' : 'Oui, supprimer'}
          </button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .lib-wrap { display: flex; flex-direction: column; gap: 14px; }
  .lib-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .lib-head h2 { margin: 0; font-size: 16px; display: inline-flex; align-items: center; gap: 8px; }
  .lib-sub { margin: 4px 0 0; font-size: 12.5px; color: var(--text-secondary); }
  .lib-stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 10px; }
  .stat-pill {
    padding: 10px 12px; border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle); background: var(--bg-elevated);
    display: flex; flex-direction: column; gap: 3px;
  }
  .stat-pill span { font-size: 11px; color: var(--text-muted); display: inline-flex; align-items: center; gap: 4px; }
  .stat-pill strong { font-size: 13px; color: var(--text-primary); }
  .lib-filters { display: flex; flex-direction: column; gap: 10px; }
  .lib-search {
    display: flex; align-items: center; gap: 8px; padding: 0 12px; height: 36px;
    border-radius: var(--radius-sm); border: 1px solid var(--border-strong);
    background: var(--bg-input); color: var(--text-muted);
  }
  .lib-search input { flex: 1; border: none; background: transparent; outline: none; color: var(--text-primary); font-size: 12.5px; }
  .cat-pills { display: flex; flex-wrap: wrap; gap: 6px; }
  .cat-pill {
    padding: 5px 10px; border-radius: 999px; border: 1px solid var(--border-subtle);
    background: var(--bg-elevated); color: var(--text-secondary); font-size: 11.5px; font-weight: 500;
  }
  .cat-pill.active { border-color: var(--accent); background: var(--accent-soft); color: var(--accent); }
  .pkg-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(290px, 1fr)); gap: 12px; }
  .pkg-card {
    padding: 13px; border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle); background: var(--bg-elevated);
    display: flex; flex-direction: column; gap: 8px;
  }
  .pkg-top { display: flex; align-items: flex-start; justify-content: space-between; gap: 8px; }
  .pkg-name { font-family: var(--font-mono); font-size: 13.5px; font-weight: 700; color: var(--accent); display: block; }
  .pkg-cat { font-size: 11px; color: var(--text-muted); }
  .pkg-badges { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; justify-content: flex-end; }
  .size-badge { font-size: 11px; font-weight: 600; padding: 2px 7px; border-radius: 999px; background: var(--bg-soft); color: var(--text-primary); }

  .render-box {
    background: #ffffff;
    color: #0f172a;
    border-radius: var(--radius-sm);
    border: 1px solid rgba(148, 163, 184, 0.35);
    padding: 8px 10px;
    min-height: 68px;
    display: grid;
    place-items: center;
    overflow: hidden;
  }
  .render-svg { width: 100%; height: 64px; }
  .pv-math { font-family: Georgia, serif; font-size: 13px; color: #0f172a; text-align: center; }
  .pv-table { width: 100%; border-collapse: collapse; font-size: 10.5px; font-family: Georgia, serif; }
  .pv-table thead tr { border-top: 1.5px solid #0f172a; border-bottom: 1px solid #0f172a; }
  .pv-table tbody { border-bottom: 1.5px solid #0f172a; }
  .pv-table th, .pv-table td { padding: 2px 6px; text-align: left; }
  .pv-tcb { width: 100%; border: 1.5px solid #1d4ed8; border-radius: 5px; overflow: hidden; font-size: 10.5px; }
  .pv-tcb-head { background: #1d4ed8; color: #fff; padding: 2px 8px; font-weight: 700; }
  .pv-tcb-body { background: #eff6ff; padding: 4px 8px; color: #1e3a8a; }
  .pv-code-render {
    width: 100%; background: #1e293b; color: #e2e8f0; border-radius: 4px;
    padding: 6px 8px; font-family: var(--font-mono); font-size: 10.5px;
  }
  .pv-code-render .kw { color: #93c5fd; font-weight: 700; }
  .pv-code-render .str { color: #86efac; }
  .pv-lang { font-family: Georgia, serif; font-size: 12.5px; color: #0f172a; }
  .pv-swatches { display: flex; gap: 8px; }
  .pv-swatches i { display: inline-block; width: 22px; height: 22px; border-radius: 4px; }
  .pv-subfigs { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; width: 85%; }
  .pv-subfigs div {
    height: 44px; border-radius: 4px; background: #e2e8f0; border: 1px solid #cbd5e1;
    display: grid; align-items: end; justify-items: center; padding-bottom: 2px; font-size: 10px;
  }
  .pv-generic { font-family: var(--font-mono); font-size: 10.5px; color: #334155; text-align: center; }

  .pkg-desc { margin: 0; font-size: 12px; line-height: 1.45; color: var(--text-secondary); }
  .pkg-code { margin: 0; padding: 7px 9px; border-radius: var(--radius-sm); background: var(--bg-input); font-size: 11px; color: var(--text-primary); overflow-x: auto; }
  .pkg-foot { display: flex; align-items: center; justify-content: space-between; gap: 6px; margin-top: auto; flex-wrap: wrap; }
  .pkg-note { font-size: 10.5px; color: var(--text-muted); }
  .pkg-actions { display: flex; gap: 5px; flex-wrap: wrap; }
  .btn-xs { min-height: 26px; padding: 0 8px; font-size: 11px; }
  .danger-outline:hover { border-color: var(--danger); color: var(--danger); }

  .modal-backdrop {
    position: fixed; inset: 0; z-index: 9500;
    background: rgba(15, 23, 42, 0.58); backdrop-filter: blur(4px);
    display: grid; place-items: center; padding: 16px;
  }
  .modal-card {
    max-width: 460px; width: 100%; padding: 20px;
    display: flex; flex-direction: column; gap: 14px;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.45);
  }
  .modal-head { display: flex; align-items: flex-start; gap: 12px; }
  .modal-head h3 { margin: 0; font-size: 15.5px; }
  .modal-sub { margin: 4px 0 0; font-size: 12px; color: var(--text-secondary); }
  .warn-circle {
    width: 38px; height: 38px; border-radius: 999px; flex-shrink: 0;
    display: grid; place-items: center;
    background: rgba(245, 158, 11, 0.16); color: #f59e0b;
  }
  .modal-warn {
    padding: 10px 12px; border-radius: var(--radius-sm);
    background: rgba(245, 158, 11, 0.1); border: 1px solid rgba(245, 158, 11, 0.35);
    font-size: 12px; line-height: 1.45; color: var(--text-primary);
  }
  .modal-actions { display: flex; justify-content: flex-end; gap: 10px; }
  .danger-solid { background: #dc2626; border-color: #dc2626; }
</style>
