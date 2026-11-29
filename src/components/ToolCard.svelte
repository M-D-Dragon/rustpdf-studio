<script lang="ts">
  import type { ToolModuleDescriptor } from '$lib/services/tauri';
  import LucideIcon from './LucideIcon.svelte';
  import { ArrowUpRight } from 'lucide-svelte';

  let {
    tool,
    onopen,
  }: {
    tool: ToolModuleDescriptor;
    onopen: (id: string) => void;
  } = $props();

  const categoryLabels: Record<string, string> = {
    pdf: 'PDF',
    image: 'Image',
    media: 'Audio & Vidéo',
    office: 'Office',
    latex: 'LaTeX',
    batch: 'Traitement par lots',
    projects: 'Projets',
  };

  const categoryColors: Record<string, string> = {
    pdf: '#e85d3f',
    image: '#38bdf8',
    media: '#a855f7',
    office: '#22c55e',
    latex: '#f59e0b',
    batch: '#06b6d4',
    projects: '#ec4899',
  };

  let accent = $derived(categoryColors[tool.category] ?? 'var(--accent)');

  function statusLabel(state: ToolModuleDescriptor['availability']) {
    if (state === 'ready') return 'Prêt';
    if (state === 'missing_dependency') return 'Moteur requis';
    return 'Planifié';
  }

  function statusClass(state: ToolModuleDescriptor['availability']) {
    if (state === 'ready') return 'badge-ready';
    if (state === 'missing_dependency') return 'badge-missing';
    return 'badge-planned';
  }
</script>

<button
  type="button"
  class="tool-card"
  style="--card-accent: {accent}"
  onclick={() => onopen(tool.id)}
>
  <div class="tool-card-top">
    <div class="tool-icon">
      <LucideIcon name={tool.icon} size={19} />
    </div>
    <div class="tool-meta-right">
      <span class="badge {statusClass(tool.availability)}">
        {statusLabel(tool.availability)}
      </span>
    </div>
  </div>

  <div class="tool-body">
    <div class="tool-title-row">
      <h3 class="tool-name">{tool.name}</h3>
      <span class="tool-arrow" aria-hidden="true">
        <ArrowUpRight size={15} />
      </span>
    </div>
    <p class="tool-desc">{tool.description}</p>
  </div>

  <div class="tool-footer">
    <span class="tool-cat">{categoryLabels[tool.category] ?? tool.category}</span>
    {#if tool.loaded}
      <span class="loaded-dot" title="Module chargé en mémoire">Actif</span>
    {/if}
  </div>
</button>

<style>
  .tool-card {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    text-align: left;
    gap: 14px;
    padding: 16px;
    border-radius: var(--radius-md);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    box-shadow: var(--shadow-card);
    transition: transform var(--transition-fast), border-color var(--transition-fast),
      background var(--transition-fast);
    overflow: hidden;
  }

  .tool-card::before {
    content: '';
    position: absolute;
    inset: 0 0 auto 0;
    height: 2px;
    background: var(--card-accent);
    opacity: 0.45;
    transition: opacity var(--transition-fast);
  }

  .tool-card:hover {
    transform: translateY(-2px);
    background: var(--bg-card-hover);
    border-color: var(--border-strong);
  }

  .tool-card:hover::before {
    opacity: 1;
  }

  .tool-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .tool-icon {
    width: 38px;
    height: 38px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--card-accent) 14%, transparent);
    color: var(--card-accent);
    border: 1px solid color-mix(in srgb, var(--card-accent) 26%, transparent);
  }

  .tool-title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 6px;
  }

  .tool-name {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .tool-arrow {
    color: var(--text-muted);
    opacity: 0;
    transform: translate(-3px, 3px);
    transition: opacity var(--transition-fast), transform var(--transition-fast);
  }

  .tool-card:hover .tool-arrow {
    opacity: 1;
    transform: translate(0, 0);
    color: var(--card-accent);
  }

  .tool-desc {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--text-secondary);
  }

  .tool-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 10px;
    border-top: 1px solid var(--border-subtle);
    font-size: 11px;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .loaded-dot {
    color: var(--success);
    font-weight: 600;
  }
</style>
