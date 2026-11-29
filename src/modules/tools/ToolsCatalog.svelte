<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import type { ModuleCategory } from '$lib/services/tauri';
  import ToolCard from '$lib/components/ToolCard.svelte';
  import { Search, Info } from 'lucide-svelte';

  let { categoryFilter = null }: { categoryFilter?: ModuleCategory | null } = $props();
  let query = $state('');

  const categoryMeta: Record<string, { title: string; guide: string }> = {
    pdf: {
      title: 'Outils PDF',
      guide: 'Fusionnez, découpez, réorganisez, compressez, annotez ou protégez par mot de passe AES-128 directement en local.',
    },
    image: {
      title: 'Traitement d’images',
      guide: 'Convertissez (WebP, PNG, JPEG), compressez, recadrez, créez des collages ou détourage + OCR Tesseract.',
    },
    media: {
      title: 'Audio & Vidéo',
      guide: 'Compressez rapidement vos vidéos (GPU ou CPU rapide) sans limite de taille, découpez, normalisez ou créez des GIF.',
    },
    office: {
      title: 'Conversions Office',
      guide: 'Convertissez CSV, Markdown, Word, Excel ou PowerPoint ↔ PDF avec choix du moteur (natif Rust ou LibreOffice).',
    },
    latex: {
      title: 'LaTeX Studio',
      guide: 'Rédigez en LaTeX avec 12 modèles complets, aperçu structuré en direct et compilation isolée.',
    },
    batch: {
      title: 'Traitement par lots (Batch)',
      guide: 'Gagnez du temps en compressant ou convertissant une file complète de PDF, images, vidéos ou pistes audio d’un seul clic.',
    },
    projects: {
      title: 'Projets',
      guide: 'Centralisez vos documents, versions historiques et pièces jointes en local dans SQLite.',
    },
  };

  const orderedCategories: ModuleCategory[] = [
    'pdf',
    'media',
    'image',
    'batch',
    'office',
    'latex',
    'projects',
  ];

  let filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return appStore.modules.filter((m) => {
      if (categoryFilter && m.category !== categoryFilter) return false;
      if (!q) return true;
      return (
        m.name.toLowerCase().includes(q) ||
        m.description.toLowerCase().includes(q) ||
        m.id.toLowerCase().includes(q)
      );
    });
  });

  let groupedByCategory = $derived.by(() => {
    if (categoryFilter || query.trim()) return [];
    return orderedCategories
      .map((cat) => ({
        cat,
        meta: categoryMeta[cat],
        items: filtered.filter((t) => t.category === cat),
      }))
      .filter((g) => g.items.length > 0);
  });
</script>

<div class="catalog animate-enter">
  <div class="catalog-head">
    <div>
      <h1>{categoryFilter ? categoryMeta[categoryFilter]?.title : 'Tous les outils'}</h1>
      <p class="catalog-sub">
        {#if categoryFilter && categoryMeta[categoryFilter]}
          {categoryMeta[categoryFilter].guide}
        {:else}
          Cliquez sur n’importe quelle carte pour ouvrir l’atelier correspondant, voir le mode d’emploi et tester sur vos fichiers.
        {/if}
      </p>
    </div>

    <div class="catalog-search">
      <Search size={15} />
      <input bind:value={query} type="text" placeholder="Rechercher un outil (ex: vidéo, pdf, aes...)" />
    </div>
  </div>

  {#if !categoryFilter && !query.trim()}
    <div class="catalog-tip panel">
      <Info size={16} />
      <span>
        Astuce : les outils sont classés ci-dessous par famille. À l’intérieur de chaque outil, un encadré
        <strong>« Comment ça marche »</strong> et un <strong>aperçu de taille estimée</strong> vous guident avant validation.
      </span>
    </div>

    {#each groupedByCategory as group}
      <section class="cat-section">
        <div class="cat-section-head">
          <div>
            <h2>{group.meta.title} <span class="cat-count tabular-nums">{group.items.length}</span></h2>
            <p>{group.meta.guide}</p>
          </div>
        </div>
        <div class="catalog-grid">
          {#each group.items as tool (tool.id)}
            <ToolCard {tool} onopen={(id) => appStore.openTool(id)} />
          {/each}
        </div>
      </section>
    {/each}
  {:else}
    <div class="catalog-grid">
      {#each filtered as tool (tool.id)}
        <ToolCard {tool} onopen={(id) => appStore.openTool(id)} />
      {/each}
    </div>
  {/if}
</div>

<style>
  .catalog {
    max-width: 1280px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 22px;
  }

  .catalog-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .catalog-head h1 {
    font-size: 24px;
  }

  .catalog-sub {
    margin: 4px 0 0;
    color: var(--text-secondary);
    font-size: 13.5px;
    max-width: 72ch;
  }

  .catalog-search {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 300px;
    padding: 0 12px;
    height: 36px;
    background: var(--bg-input);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
  }

  .catalog-search input {
    width: 100%;
    border: none;
    background: transparent;
    outline: none;
    color: var(--text-primary);
  }

  .catalog-tip {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .catalog-tip :global(svg) {
    color: var(--accent);
    flex-shrink: 0;
  }

  .cat-section {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .cat-section-head h2 {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 17px;
  }

  .cat-section-head p {
    margin: 3px 0 0;
    font-size: 12.5px;
    color: var(--text-muted);
  }

  .cat-count {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
  }

  .catalog-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
    gap: 14px;
  }
</style>
