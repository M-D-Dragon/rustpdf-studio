<script lang="ts">
  import { appStore, type NavSection } from '$lib/stores/app.svelte';
  import { tr } from '$lib/stores/i18n';
  import ToolCard from '$lib/components/ToolCard.svelte';
  import {
    Search,
    FileText,
    Image,
    Film,
    AudioLines,
    FileSpreadsheet,
    FileCode2,
    FolderKanban,
    Layers,
    ArrowRight,
    ShieldCheck,
    Clock,
    HelpCircle,
    Cpu,
    FolderArchive,
  } from 'lucide-svelte';

  let localSearch = $state('');
  let showGuide = $state(true);

  const categories: { id: NavSection; label: string; desc: string; icon: any; color: string }[] = [
    { id: 'video', label: 'Vidéo (7 outils)', desc: 'Compresser GPU, découper, GIF, 720p', icon: Film, color: '#8b5cf6' },
    { id: 'audio', label: 'Audio (4 outils)', desc: 'Convertir, découper, effets, fusion', icon: AudioLines, color: '#ec4899' },
    { id: 'pdf', label: 'PDF (13 outils)', desc: 'Fusion, split, censure, signature, AES', icon: FileText, color: '#e85d3f' },
    { id: 'image', label: 'Images (6 outils)', desc: 'Conversion, taille, filtres, détourage', icon: Image, color: '#38bdf8' },
    { id: 'batch', label: 'Traitement par lots', desc: 'Compresser plusieurs fichiers d’un coup', icon: Layers, color: '#06b6d4' },
    { id: 'office', label: 'Office (4 outils)', desc: 'CSV, Markdown, Word/Excel/PPT ↔ PDF', icon: FileSpreadsheet, color: '#22c55e' },
    { id: 'latex', label: 'LaTeX Studio', desc: 'Éditeur, modèles & compilation', icon: FileCode2, color: '#f59e0b' },
    { id: 'projects', label: 'Mes Projets', desc: 'Versions & pièces jointes locales', icon: FolderKanban, color: '#ec4899' },
  ];

  let displayedTools = $derived.by(() => {
    const q = localSearch.trim().toLowerCase();
    if (q) {
      return appStore.modules.filter(
        (m) =>
          m.name.toLowerCase().includes(q) ||
          m.description.toLowerCase().includes(q) ||
          m.category.toLowerCase().includes(q)
      );
    }
    const topIds = new Set(appStore.dashboard?.topTools.map((t) => t.toolId) ?? []);
    const ranked = [...appStore.modules].sort((a, b) => {
      const aTop = topIds.has(a.id) ? 1 : 0;
      const bTop = topIds.has(b.id) ? 1 : 0;
      if (aTop !== bTop) return bTop - aTop;
      return Number(b.featured) - Number(a.featured);
    });
    return ranked.slice(0, 6);
  });

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} o`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} Ko`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} Mo`;
  }
</script>

<div class="dashboard animate-enter">
  <!-- Asymmetric Studio Header & Quick Actions -->
  <section class="hero-grid">
    <div class="hero-main panel">
      <div class="hero-kicker">
        <ShieldCheck size={14} />
        <span>{tr(appStore.language, 'heroKicker')}</span>
      </div>
      <h1>{tr(appStore.language, 'heroTitle')}</h1>
      <p class="hero-lead">
        {tr(appStore.language, 'heroLead')}
      </p>

      <div class="hero-search-row">
        <div class="search-wrap">
          <Search size={16} />
          <input
            bind:value={localSearch}
            type="text"
            class="hero-search-input"
            placeholder="Filtrer les outils (compression, fusion 1-10, pdf, image, ffmpeg, latex...)"
          />
        </div>
        <button type="button" class="btn btn-primary hero-cta" onclick={() => appStore.navigate('all-tools')}>
          {tr(appStore.language, 'fullCatalog')} <ArrowRight size={15} />
        </button>
      </div>
      <div class="hero-quick-links">
        <button type="button" class="hero-chip" onclick={() => appStore.openTool('merge.studio')}>
          <Layers size={14} />
          <span>Fusion & Assemblage (1→10)</span>
        </button>
        <button type="button" class="hero-chip" onclick={() => appStore.openTool('storage.zip_extract')}>
          <FolderArchive size={14} />
          <span>Dézippeur Économe SSD</span>
        </button>
        <button type="button" class="hero-chip" onclick={() => appStore.navigate('system')}>
          <Cpu size={14} />
          <span>Système & Matériel PC</span>
        </button>
      </div>
    </div>

    <div class="hero-side panel">
      <div class="side-title">{tr(appStore.language, 'quickAccess')}</div>
      <div class="quick-actions">
        <button type="button" class="quick-btn" onclick={() => appStore.openTool('video.compress')}>
          <Film size={16} />
          <span>Compresser une Vidéo (GPU)</span>
        </button>
        <button type="button" class="quick-btn" onclick={() => appStore.openTool('audio.convert')}>
          <AudioLines size={16} />
          <span>Convertir un Audio</span>
        </button>
        <button type="button" class="quick-btn" onclick={() => appStore.openTool('pdf.compress')}>
          <FileText size={16} />
          <span>Compresser un PDF</span>
        </button>
        <button type="button" class="quick-btn" onclick={() => appStore.openTool('batch.queue')}>
          <Layers size={16} />
          <span>Traitement par lots (Batch)</span>
        </button>
        <button type="button" class="quick-btn" onclick={() => appStore.openTool('storage.zip_extract')}>
          <FolderArchive size={16} />
          <span>Dézippeur Économe SSD</span>
        </button>
        <button type="button" class="quick-btn" onclick={() => appStore.navigate('system')}>
          <Cpu size={16} />
          <span>Système & Matériel PC</span>
        </button>
      </div>
    </div>
  </section>

  <!-- Step-by-step App Onboarding Guide -->
  <section class="panel onboarding-card">
    <div class="onboarding-head">
      <div class="onboarding-title">
        <HelpCircle size={16} />
        <span>Comment fonctionne RustPDF Studio ? (En 3 étapes)</span>
      </div>
      <button type="button" class="link-btn" onclick={() => (showGuide = !showGuide)}>
        {showGuide ? 'Masquer le guide' : 'Afficher le guide'}
      </button>
    </div>
    {#if showGuide}
      <div class="onboarding-steps">
        <div class="step-pill">
          <span class="step-num">1</span>
          <div>
            <strong>Choisissez un outil ou une catégorie</strong>
            <p>PDF, Vidéo/Audio, Images, Traitement par lots ou Office ci-dessous (ou via <code>Ctrl+K</code>).</p>
          </div>
        </div>
        <div class="step-pill">
          <span class="step-num">2</span>
          <div>
            <strong>Glissez vos fichiers & consultez l’aperçu</strong>
            <p>Réglez vos options et vérifiez la taille estimée avant de lancer le traitement.</p>
          </div>
        </div>
        <div class="step-pill">
          <span class="step-num">3</span>
          <div>
            <strong>Validez avec progression en direct</strong>
            <p>Suivez la barre d’avancement, exportez une copie ou cochez « Remplacer directement ».</p>
          </div>
        </div>
      </div>
    {/if}
  </section>

  <!-- Visual Category Strip -->
  <section class="section-block">
    <div class="section-head">
      <h2>{tr(appStore.language, 'workDomains')}</h2>
    </div>
    <div class="category-grid">
      {#each categories as cat}
        {@const Icon = cat.icon}
        <button
          type="button"
          class="category-tile"
          style="--cat-color: {cat.color}"
          onclick={() => appStore.navigate(cat.id)}
        >
          <span class="cat-ico"><Icon size={18} /></span>
          <span class="cat-text">
            <span class="cat-title">{cat.label}</span>
            <span class="cat-desc">{cat.desc}</span>
          </span>
        </button>
      {/each}
    </div>
  </section>

  <!-- Most Used / Filtered Tools -->
  <section class="section-block">
    <div class="section-head">
      <h2>{localSearch.trim() ? tr(appStore.language, 'searchResults') : tr(appStore.language, 'topTools')}</h2>
      <button type="button" class="link-btn" onclick={() => appStore.navigate('all-tools')}>
        Voir les {appStore.modules.length} outils
      </button>
    </div>
    <div class="tools-grid">
      {#each displayedTools as tool (tool.id)}
        <ToolCard {tool} onopen={(id) => appStore.openTool(id)} />
      {/each}
    </div>
  </section>

  <!-- Studio Ledger: Recent Files & Recent Projects -->
  <section class="ledger-grid">
    <div class="panel ledger-panel">
      <div class="ledger-head">
        <h3>{tr(appStore.language, 'recentFiles')}</h3>
        <button type="button" class="link-btn" onclick={() => appStore.navigate('history')}>
          {tr(appStore.language, 'history')}
        </button>
      </div>
      {#if !appStore.dashboard?.recentFiles.length}
        <div class="ledger-empty">
          <Clock size={18} />
          <span>{tr(appStore.language, 'noRecentFiles')}</span>
        </div>
      {:else}
        <ul class="ledger-list">
          {#each appStore.dashboard.recentFiles as file}
            <li class="ledger-row">
              <div class="ledger-main">
                <span class="ledger-name">{file.fileName}</span>
                <span class="ledger-sub">{file.toolId} · {formatBytes(file.fileSize)}</span>
              </div>
              <span class="ledger-time tabular-nums">{file.processedAt.slice(0, 10)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    <div class="panel ledger-panel">
      <div class="ledger-head">
        <h3>{tr(appStore.language, 'recentProjects')}</h3>
        <button type="button" class="link-btn" onclick={() => appStore.navigate('projects')}>
          Gérer
        </button>
      </div>
      {#if !appStore.dashboard?.recentProjects.length}
        <div class="ledger-empty">
          <FolderKanban size={18} />
          <span>{tr(appStore.language, 'noRecentProjects')}</span>
        </div>
      {:else}
        <ul class="ledger-list">
          {#each appStore.dashboard.recentProjects as proj}
            <li class="ledger-row">
              <div class="ledger-main">
                <span class="ledger-name">{proj.name}</span>
                <span class="ledger-sub">
                  {proj.kind} · {proj.versionCount} version(s) · {proj.assetCount} pièce(s)
                </span>
              </div>
              <span class="ledger-time tabular-nums">{proj.updatedAt.slice(0, 10)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </section>
</div>

<style>
  .dashboard {
    display: flex;
    flex-direction: column;
    gap: 26px;
    max-width: 1280px;
    margin: 0 auto;
  }

  .hero-grid {
    display: grid;
    grid-template-columns: 1.7fr 1fr;
    gap: 16px;
  }

  .hero-main {
    padding: 24px 26px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    background:
      radial-gradient(600px circle at 95% 0%, var(--accent-soft), transparent 60%),
      var(--bg-card);
  }

  .hero-kicker {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--accent);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .hero-main h1 {
    font-size: clamp(22px, 2.5vw, 30px);
    line-height: 1.15;
  }

  .hero-lead {
    margin: 0;
    max-width: 60ch;
    color: var(--text-secondary);
    font-size: 13.5px;
  }

  .hero-search-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    margin-top: 4px;
  }

  .search-wrap {
    flex: 1 1 260px;
    min-width: 220px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px;
    background: var(--bg-input);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
  }

  .hero-cta {
    flex-shrink: 0;
    white-space: nowrap;
  }

  .hero-quick-links {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .hero-chip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 7px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    color: var(--text-primary);
    font-size: 12.5px;
    font-weight: 500;
    white-space: nowrap;
    transition: border-color var(--transition-fast), background var(--transition-fast);
  }
  .hero-chip:hover {
    border-color: var(--accent);
    background: var(--bg-card-hover);
  }

  @media (max-width: 980px) {
    .hero-grid {
      grid-template-columns: 1fr;
    }
  }

  .hero-search-input {
    width: 100%;
    height: 36px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    outline: none;
  }

  .hero-side {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .onboarding-card {
    padding: 14px 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .onboarding-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .onboarding-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
    font-weight: 600;
  }

  .onboarding-title :global(svg) {
    color: var(--accent);
  }

  .onboarding-steps {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 12px;
  }

  .step-pill {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }

  .step-pill strong {
    font-size: 12.5px;
    display: block;
    margin-bottom: 2px;
  }

  .step-pill p {
    margin: 0;
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .step-num {
    width: 22px;
    height: 22px;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 12px;
    font-weight: 700;
  }

  .side-title {
    font-size: 12px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .quick-actions {
    display: grid;
    grid-template-columns: 1fr;
    gap: 8px;
  }

  .quick-btn {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 13px;
    font-weight: 500;
    color: var(--text-primary);
    transition: border-color var(--transition-fast), background var(--transition-fast);
  }

  .quick-btn:hover {
    border-color: var(--accent);
    background: var(--bg-card-hover);
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 12px;
  }

  .section-head h2 {
    font-size: 17px;
    font-weight: 600;
  }

  .link-btn {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--accent);
  }

  .category-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(195px, 1fr));
    gap: 10px;
  }

  .category-tile {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    text-align: left;
    transition: border-color var(--transition-fast), transform var(--transition-fast);
  }

  .category-tile:hover {
    border-color: var(--cat-color);
    transform: translateY(-1px);
  }

  .cat-ico {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--cat-color) 15%, transparent);
    color: var(--cat-color);
    flex-shrink: 0;
  }

  .cat-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .cat-title {
    font-weight: 600;
    font-size: 13.5px;
  }

  .cat-desc {
    font-size: 11.5px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tools-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(265px, 1fr));
    gap: 14px;
  }

  .ledger-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }

  .ledger-panel {
    padding: 18px 20px;
  }

  .ledger-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 12px;
  }

  .ledger-head h3 {
    font-size: 15px;
  }

  .ledger-empty {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 20px 0;
    color: var(--text-muted);
    font-size: 13px;
  }

  .ledger-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ledger-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
  }

  .ledger-main {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .ledger-name {
    font-weight: 500;
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ledger-sub {
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .ledger-time {
    font-size: 11.5px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  @media (max-width: 960px) {
    .hero-grid,
    .ledger-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
