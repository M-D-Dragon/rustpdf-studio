<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import type { ModuleCategory } from '$lib/services/tauri';
  import ToolCard from '$lib/components/ToolCard.svelte';
  import { Search } from 'lucide-svelte';

  let { categoryFilter = null }: { categoryFilter?: ModuleCategory | null } = $props();
  let query = $state('');

  const categoryTitles: Record<string, string> = {
    pdf: 'Outils PDF',
    image: 'Traitement d’images',
    media: 'Audio & Vidéo',
    office: 'Conversions Office',
    latex: 'LaTeX Studio',
    projects: 'Projets',
  };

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
</script>

<div class="catalog animate-enter">
  <div class="catalog-head">
    <div>
      <h1>{categoryFilter ? categoryTitles[categoryFilter] : 'Tous les outils'}</h1>
      <p class="catalog-sub">
        Chaque module est chargé à la demande et vérifie ses dépendances locales.
      </p>
    </div>

    <div class="catalog-search">
      <Search size={15} />
      <input bind:value={query} type="text" placeholder="Filtrer..." />
    </div>
  </div>

  <div class="catalog-grid">
    {#each filtered as tool (tool.id)}
      <ToolCard {tool} onopen={(id) => appStore.openTool(id)} />
    {/each}
  </div>
</div>

<style>
  .catalog {
    max-width: 1280px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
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
  }

  .catalog-search {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 260px;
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

  .catalog-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
    gap: 14px;
  }
</style>
