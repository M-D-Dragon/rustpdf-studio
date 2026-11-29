<script lang="ts">
  import { toolGuides } from '$lib/stores/toolGuides';
  import { HelpCircle, ChevronDown, ChevronUp, Lightbulb } from 'lucide-svelte';

  let { toolId }: { toolId: string } = $props();

  let expanded = $state(false);
  let guide = $derived(toolGuides[toolId] ?? null);
</script>

{#if guide}
  <div class="guide-box">
    <button
      type="button"
      class="guide-toggle"
      aria-expanded={expanded}
      onclick={() => (expanded = !expanded)}
    >
      <span class="guide-toggle-left">
        <HelpCircle size={15} />
        <span class="guide-summary"><strong>Comment ça marche :</strong> {guide.what}</span>
      </span>
      <span class="guide-chev">
        {expanded ? 'Masquer' : 'Voir les étapes'}
        {#if expanded}
          <ChevronUp size={14} />
        {:else}
          <ChevronDown size={14} />
        {/if}
      </span>
    </button>

    {#if expanded}
      <div class="guide-body">
        <ol class="guide-steps">
          {#each guide.steps as step}
            <li>{step}</li>
          {/each}
        </ol>
        {#if guide.tips.length > 0}
          <div class="guide-tips">
            {#each guide.tips as tip}
              <div class="guide-tip">
                <Lightbulb size={13} />
                <span>{tip}</span>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .guide-box {
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    overflow: hidden;
  }

  .guide-toggle {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 14px;
    text-align: left;
    color: var(--text-secondary);
    transition: background var(--transition-fast);
  }

  .guide-toggle:hover {
    background: var(--bg-elevated);
    color: var(--text-primary);
  }

  .guide-toggle-left {
    display: flex;
    align-items: center;
    gap: 9px;
    font-size: 12.5px;
    line-height: 1.4;
  }

  .guide-toggle-left :global(svg) {
    color: var(--accent);
    flex-shrink: 0;
  }

  .guide-chev {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--accent);
    white-space: nowrap;
  }

  .guide-body {
    padding: 0 14px 12px 38px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .guide-steps {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .guide-tips {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-top: 4px;
  }

  .guide-tip {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    font-size: 12px;
    color: var(--text-muted);
  }

  .guide-tip :global(svg) {
    color: var(--warning);
    flex-shrink: 0;
    margin-top: 2px;
  }
</style>
