<script lang="ts">
  import { Sparkles } from 'lucide-svelte';

  export interface PresetOption {
    id: string;
    label: string;
    hint: string;
  }

  let {
    title = 'Modes de compression prédéfinis',
    items,
    activeId = '',
    onselect,
  }: {
    title?: string;
    items: PresetOption[];
    activeId?: string;
    onselect: (id: string) => void;
  } = $props();
</script>

<div class="preset-bar">
  <div class="preset-head">
    <Sparkles size={13} />
    <span>{title}</span>
  </div>
  <div class="preset-grid">
    {#each items as item (item.id)}
      <button
        type="button"
        class="preset-chip"
        class:active={activeId === item.id}
        onclick={() => onselect(item.id)}
      >
        <strong>{item.label}</strong>
        <span>{item.hint}</span>
      </button>
    {/each}
  </div>
</div>

<style>
  .preset-bar {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }

  .preset-head {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.03em;
    color: var(--text-muted);
    text-transform: uppercase;
  }

  .preset-head :global(svg) {
    color: var(--accent);
  }

  .preset-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 8px;
  }

  .preset-chip {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 9px 11px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
    transition: border-color 0.16s ease, background 0.16s ease, transform 0.12s ease;
  }

  .preset-chip:hover {
    border-color: var(--accent);
    transform: translateY(-1px);
  }

  .preset-chip.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  .preset-chip strong {
    font-size: 12.5px;
    font-weight: 600;
  }

  .preset-chip span {
    font-size: 11px;
    color: var(--text-secondary);
  }
</style>
