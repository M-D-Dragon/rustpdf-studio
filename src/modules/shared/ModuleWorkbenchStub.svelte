<script lang="ts">
  import { appStore } from '$lib/stores/app.svelte';
  import { ArrowLeft, Cpu, ShieldAlert } from 'lucide-svelte';
  import LucideIcon from '$lib/components/LucideIcon.svelte';

  let tool = $derived(appStore.activeToolDescriptor);
</script>

{#if tool}
  <div class="module-shell animate-enter">
    <div class="module-head">
      <button type="button" class="btn btn-secondary" onclick={() => appStore.closeTool()}>
        <ArrowLeft size={15} /> Retour
      </button>
      <div class="module-id font-mono">{tool.id}</div>
    </div>

    <div class="panel module-card">
      <div class="mod-top">
        <div class="mod-ico"><LucideIcon name={tool.icon} size={22} /></div>
        <div>
          <h1>{tool.name}</h1>
          <p class="mod-desc">{tool.description}</p>
        </div>
      </div>

      <div class="mod-meta-grid">
        <div class="meta-box">
          <div class="meta-label"><Cpu size={14} /> Dépendances déclarées</div>
          <div class="meta-val">{tool.dependencies.join(', ')}</div>
        </div>
        <div class="meta-box">
          <div class="meta-label"><ShieldAlert size={14} /> État du module</div>
          <div class="meta-val">
            {tool.availabilityNote ?? 'Prêt'} · Chargement paresseux actif
          </div>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .module-shell {
    max-width: 920px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .module-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .module-id {
    font-size: 12px;
    color: var(--text-muted);
  }

  .module-card {
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .mod-top {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .mod-ico {
    width: 46px;
    height: 46px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-md);
    background: var(--accent-soft);
    color: var(--accent);
  }

  .mod-desc {
    margin: 4px 0 0;
    color: var(--text-secondary);
  }

  .mod-meta-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  .meta-box {
    padding: 14px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }

  .meta-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-muted);
    margin-bottom: 6px;
  }

  .meta-val {
    font-size: 13px;
    font-weight: 500;
  }
</style>
