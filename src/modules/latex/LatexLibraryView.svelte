<script lang="ts">
  import { onMount } from 'svelte';
  import { api, formatBackendError, type LatexLibraryReport, type LatexPackageInfo } from '$lib/services/tauri';
  import { appStore } from '$lib/stores/app.svelte';
  import { BookOpen, Check, Copy, HardDrive, Plus, RefreshCw, Search } from 'lucide-svelte';

  let {
    onInsertSnippet,
  }: {
    onInsertSnippet?: (snippet: string) => void;
  } = $props();

  let report = $state<LatexLibraryReport | null>(null);
  let loading = $state(false);
  let query = $state('');
  let activeCategory = $state('Toutes');
  let copiedName = $state<string | null>(null);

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
        Catalogue des extensions essentielles avec poids estimé en Mo, statut sur votre PC et insertion en 1 clic.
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
        <span>Paquets prêts</span>
        <strong class="tabular-nums">{report.installedCount} / {report.totalCount}</strong>
      </div>
      <div class="stat-pill">
        <span>Poids catalogue</span>
        <strong class="tabular-nums">{report.totalCatalogSizeMb.toFixed(1)} Mo</strong>
      </div>
      <div class="stat-pill">
        <span><HardDrive size={12} /> Cache local Tectonic</span>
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
        placeholder="Rechercher un paquet (tikz, amsmath, polyglossia, booktabs...)"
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
              {pkg.installed ? 'Installé' : 'Catalogue'}
            </span>
          </div>
        </div>
        <p class="pkg-desc">{pkg.description}</p>
        <pre class="pkg-code font-mono">{pkg.snippet}</pre>
        <div class="pkg-foot">
          <span class="pkg-note">{pkg.engineNote}</span>
          <div class="pkg-actions">
            <button type="button" class="btn btn-secondary btn-xs" onclick={() => copySnippet(pkg)}>
              {#if copiedName === pkg.name}
                <Check size={12} /> Copié
              {:else}
                <Copy size={12} /> Copier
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
</div>

<style>
  .lib-wrap {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .lib-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  .lib-head h2 {
    margin: 0;
    font-size: 16px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .lib-sub {
    margin: 4px 0 0;
    font-size: 12.5px;
    color: var(--text-secondary);
  }
  .lib-stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 10px;
  }
  .stat-pill {
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .stat-pill span {
    font-size: 11px;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .stat-pill strong {
    font-size: 13.5px;
    color: var(--text-primary);
  }
  .lib-filters {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .lib-search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    height: 36px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-strong);
    background: var(--bg-input);
    color: var(--text-muted);
  }
  .lib-search input {
    flex: 1;
    border: none;
    background: transparent;
    outline: none;
    color: var(--text-primary);
    font-size: 12.5px;
  }
  .cat-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .cat-pill {
    padding: 5px 10px;
    border-radius: 999px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text-secondary);
    font-size: 11.5px;
    font-weight: 500;
  }
  .cat-pill.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .pkg-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
    gap: 12px;
  }
  .pkg-card {
    padding: 13px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .pkg-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
  }
  .pkg-name {
    font-family: var(--font-mono);
    font-size: 13.5px;
    font-weight: 700;
    color: var(--accent);
    display: block;
  }
  .pkg-cat {
    font-size: 11px;
    color: var(--text-muted);
  }
  .pkg-badges {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .size-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--bg-soft);
    color: var(--text-primary);
  }
  .pkg-desc {
    margin: 0;
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-secondary);
  }
  .pkg-code {
    margin: 0;
    padding: 7px 9px;
    border-radius: var(--radius-sm);
    background: var(--bg-input);
    font-size: 11.5px;
    color: var(--text-primary);
    overflow-x: auto;
  }
  .pkg-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-top: auto;
  }
  .pkg-note {
    font-size: 11px;
    color: var(--text-muted);
  }
  .pkg-actions {
    display: flex;
    gap: 6px;
  }
  .btn-xs {
    min-height: 26px;
    padding: 0 9px;
    font-size: 11px;
  }
</style>
