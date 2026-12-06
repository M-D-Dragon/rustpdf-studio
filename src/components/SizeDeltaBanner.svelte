<script lang="ts">
  import { ArrowRight, TrendingDown, AlertTriangle } from 'lucide-svelte';

  interface Props {
    beforeBytes: number;
    afterBytes: number;
    label?: string;
    subtitle?: string;
    isEstimate?: boolean;
  }

  let {
    beforeBytes,
    afterBytes,
    label = 'Comparaison de poids',
    subtitle = '',
    isEstimate = false,
  }: Props = $props();

  function fmt(b: number): string {
    const abs = Math.abs(b);
    if (abs < 1024 * 1024) return `${(abs / 1024).toFixed(1)} Ko`;
    if (abs < 1024 * 1024 * 1024) return `${(abs / (1024 * 1024)).toFixed(1)} Mo`;
    return `${(abs / (1024 * 1024 * 1024)).toFixed(2)} Go`;
  }

  let diffBytes = $derived(afterBytes - beforeBytes);
  let isSmaller = $derived(diffBytes < 0);
  let isLarger = $derived(diffBytes > 0);
  let pct = $derived(
    beforeBytes > 0 ? Math.round((Math.abs(diffBytes) / beforeBytes) * 100) : 0
  );
</script>

<div class="sdb-card" class:warn={isLarger} class:gain={isSmaller}>
  <div class="sdb-top">
    <span class="sdb-label">
      {label}
      {#if isEstimate}<span class="sdb-tag">Prévision</span>{/if}
    </span>
    {#if subtitle}
      <span class="sdb-sub">{subtitle}</span>
    {/if}
  </div>

  <div class="sdb-hero tabular-nums">
    <div class="sdb-flow">
      <span class="sdb-before">{fmt(beforeBytes)}</span>
      <span class="sdb-arrow" aria-hidden="true">
        <ArrowRight size={16} />
      </span>
      <span class="sdb-after">{fmt(afterBytes)}</span>
    </div>

    <div class="sdb-delta" class:gain={isSmaller} class:bloat={isLarger}>
      {#if isLarger}
        <AlertTriangle size={14} />
        <strong>+{fmt(diffBytes)} (+{pct}%)</strong>
      {:else if isSmaller}
        <TrendingDown size={14} />
        <strong>-{fmt(diffBytes)} (-{pct}%)</strong>
      {:else}
        <strong>0 Mo (identique)</strong>
      {/if}
    </div>
  </div>
</div>

<style>
  .sdb-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-left: 3px solid var(--accent);
  }
  .sdb-card.gain {
    border-left-color: var(--success);
  }
  .sdb-card.warn {
    border-left-color: var(--warning);
    background: var(--warning-soft);
  }
  .sdb-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 12px;
  }
  .sdb-label {
    font-weight: 600;
    color: var(--text-primary);
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .sdb-tag {
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    font-size: 10.5px;
    font-weight: 500;
    color: var(--text-muted);
  }
  .sdb-sub {
    color: var(--text-secondary);
  }
  .sdb-hero {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  .sdb-flow {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    font-size: 16px;
    font-weight: 700;
  }
  .sdb-before {
    color: var(--text-secondary);
  }
  .sdb-arrow {
    color: var(--accent);
    display: inline-flex;
  }
  .sdb-after {
    color: var(--text-primary);
  }
  .sdb-delta {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 11px;
    border-radius: var(--radius-pill);
    font-size: 13px;
    background: var(--bg-surface);
    color: var(--text-secondary);
  }
  .sdb-delta.gain {
    background: var(--success-soft);
    color: var(--success);
  }
  .sdb-delta.bloat {
    background: var(--warning-soft);
    border: 1px solid var(--warning);
    color: var(--warning);
  }
</style>
