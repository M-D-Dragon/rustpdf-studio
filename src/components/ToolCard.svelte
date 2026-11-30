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
    video: 'Vidéo',
    audio: 'Audio',
    image: 'Image',
    office: 'Office',
    latex: 'LaTeX',
    batch: 'Lots',
    projects: 'Projets',
  };

  const categoryColors: Record<string, string> = {
    pdf: '#e85d3f',
    video: '#8b5cf6',
    audio: '#ec4899',
    image: '#38bdf8',
    office: '#22c55e',
    latex: '#f59e0b',
    batch: '#06b6d4',
    projects: '#ec4899',
  };

  let accent = $derived(categoryColors[tool.category] ?? 'var(--accent)');

  function engineText(t: ToolModuleDescriptor) {
    if (t.availability === 'missing_dependency') return 'Moteur requis';
    if (t.availability === 'planned') return 'Planifié';
    if (t.id.startsWith('video.') && t.dependencies[0]?.includes('GPU')) return 'Local · GPU / FFmpeg';
    if (t.id.startsWith('video.') || t.id.startsWith('audio.')) return 'Local · FFmpeg';
    return 'Local · Prêt';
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
      <LucideIcon name={tool.icon} size={20} />
    </div>
    <span class="tool-arrow" aria-hidden="true">
      <ArrowUpRight size={15} />
    </span>
  </div>

  <div class="tool-body">
    <h3 class="tool-name">{tool.name}</h3>
    <p class="tool-desc">{tool.description}</p>
  </div>

  <div class="tool-footer">
    <span class="status-inline {tool.availability === 'ready' ? 'is-ready' : 'is-warn'}">
      <span class="dot"></span>
      {engineText(tool)}
    </span>
    <span class="tool-cat">{categoryLabels[tool.category] ?? tool.category}</span>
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
    padding: 18px;
    border-radius: var(--radius-lg);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    box-shadow: var(--shadow-card);
    transition: transform var(--transition-fast), border-color var(--transition-fast),
      background var(--transition-fast);
    overflow: hidden;
  }

  .tool-card:hover {
    transform: translateY(-2px);
    background: var(--bg-card-hover);
    border-color: color-mix(in srgb, var(--card-accent) 45%, var(--border-strong));
  }

  .tool-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .tool-icon {
    width: 42px;
    height: 42px;
    display: grid;
    place-items: center;
    border-radius: 12px;
    background: color-mix(in srgb, var(--card-accent) 16%, transparent);
    color: var(--card-accent);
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
    color: var(--text-primary);
  }

  .tool-body {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .tool-name {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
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
    gap: 8px;
    padding-top: 4px;
  }

  .status-inline {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    font-weight: 500;
  }

  .status-inline .dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
  }

  .status-inline.is-ready {
    color: var(--text-secondary);
  }
  .status-inline.is-ready .dot {
    background: var(--success);
  }

  .status-inline.is-warn {
    color: var(--warning);
  }
  .status-inline.is-warn .dot {
    background: var(--warning);
  }

  .tool-cat {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
  }
</style>
