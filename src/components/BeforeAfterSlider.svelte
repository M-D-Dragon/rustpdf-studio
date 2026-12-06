<script lang="ts">
  import { Columns2, SlidersHorizontal } from 'lucide-svelte';

  interface Props {
    beforeSrc: string;
    afterSrc: string;
    beforeLabel?: string;
    afterLabel?: string;
    beforeMeta?: string;
    afterMeta?: string;
  }

  let {
    beforeSrc,
    afterSrc,
    beforeLabel = 'Avant (Original)',
    afterLabel = 'Après (Résultat)',
    beforeMeta = '',
    afterMeta = '',
  }: Props = $props();

  let splitPct = $state(50);
  let mode = $state<'slider' | 'side'>('slider');
  let dragging = $state(false);
  let containerEl = $state<HTMLDivElement | null>(null);

  function updateFromPointer(clientX: number) {
    if (!containerEl) return;
    const rect = containerEl.getBoundingClientRect();
    const pct = ((clientX - rect.left) / Math.max(1, rect.width)) * 100;
    splitPct = Math.round(Math.min(98, Math.max(2, pct)));
  }

  function onPointerDown(e: PointerEvent) {
    if (mode !== 'slider' || !containerEl) return;
    containerEl.setPointerCapture(e.pointerId);
    dragging = true;
    updateFromPointer(e.clientX);
  }

  function onPointerMove(e: PointerEvent) {
    if (!dragging) return;
    updateFromPointer(e.clientX);
  }

  function onPointerUp() {
    dragging = false;
  }
</script>

<div class="ba-wrap">
  <div class="ba-bar">
    <span class="ba-title">Aperçu visuel Avant / Après</span>
    <div class="ba-modes">
      <button
        type="button"
        class="btn btn-xs {mode === 'slider' ? 'btn-primary' : 'btn-secondary'}"
        onclick={() => (mode = 'slider')}
      >
        <SlidersHorizontal size={12} /> Curseur glissable
      </button>
      <button
        type="button"
        class="btn btn-xs {mode === 'side' ? 'btn-primary' : 'btn-secondary'}"
        onclick={() => (mode = 'side')}
      >
        <Columns2 size={12} /> Côte à côte
      </button>
    </div>
  </div>

  {#if mode === 'slider'}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      bind:this={containerEl}
      class="ba-stage"
      role="slider"
      aria-label="Comparaison visuelle Avant / Après"
      aria-valuemin={2}
      aria-valuemax={98}
      aria-valuenow={splitPct}
      tabindex="0"
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      onkeydown={(e) => {
        if (e.key === 'ArrowLeft') splitPct = Math.max(2, splitPct - 4);
        if (e.key === 'ArrowRight') splitPct = Math.min(98, splitPct + 4);
      }}
    >
      <img class="ba-img base" src={afterSrc} alt={afterLabel} draggable="false" />
      <div class="ba-before-layer" style="clip-path: inset(0 {100 - splitPct}% 0 0);">
        <img class="ba-img" src={beforeSrc} alt={beforeLabel} draggable="false" />
      </div>

      <span class="ba-pill left">
        {beforeLabel}{#if beforeMeta} · {beforeMeta}{/if}
      </span>
      <span class="ba-pill right">
        {afterLabel}{#if afterMeta} · {afterMeta}{/if}
      </span>

      <div class="ba-handle" style="left: {splitPct}%;">
        <div class="ba-line"></div>
        <div class="ba-knob">↔</div>
      </div>
    </div>
  {:else}
    <div class="ba-side">
      <div class="ba-col">
        <div class="ba-col-label">{beforeLabel} {beforeMeta ? `(${beforeMeta})` : ''}</div>
        <img class="ba-side-img" src={beforeSrc} alt={beforeLabel} />
      </div>
      <div class="ba-col">
        <div class="ba-col-label accent">{afterLabel} {afterMeta ? `(${afterMeta})` : ''}</div>
        <img class="ba-side-img" src={afterSrc} alt={afterLabel} />
      </div>
    </div>
  {/if}
</div>

<style>
  .ba-wrap {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }
  .ba-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }
  .ba-title {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
  }
  .ba-modes {
    display: flex;
    gap: 6px;
  }
  .ba-stage {
    position: relative;
    width: 100%;
    max-height: 360px;
    min-height: 180px;
    overflow: hidden;
    border-radius: var(--radius-sm);
    background: #0b0e14;
    border: 1px solid var(--border-strong);
    cursor: ew-resize;
    user-select: none;
    touch-action: none;
    display: grid;
    place-items: center;
  }
  .ba-img {
    display: block;
    max-width: 100%;
    max-height: 356px;
    width: auto;
    height: auto;
    object-fit: contain;
    pointer-events: none;
  }
  .ba-before-layer {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    pointer-events: none;
  }
  .ba-pill {
    position: absolute;
    bottom: 10px;
    padding: 4px 9px;
    border-radius: var(--radius-pill);
    background: rgba(12, 16, 23, 0.78);
    backdrop-filter: blur(8px);
    border: 1px solid rgba(255, 255, 255, 0.14);
    color: #f8fafc;
    font-size: 11px;
    font-weight: 600;
    pointer-events: none;
  }
  .ba-pill.left { left: 10px; }
  .ba-pill.right {
    right: 10px;
    border-color: var(--accent);
  }
  .ba-handle {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    transform: translateX(-50%);
    pointer-events: none;
  }
  .ba-line {
    position: absolute;
    inset: 0;
    background: #ffffff;
    box-shadow: 0 0 8px rgba(0, 0, 0, 0.65);
  }
  .ba-knob {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 30px;
    height: 30px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    display: grid;
    place-items: center;
    font-size: 13px;
    font-weight: 700;
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.45);
    border: 2px solid #fff;
  }
  .ba-side {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .ba-col {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }
  .ba-col-label {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-secondary);
  }
  .ba-col-label.accent {
    color: var(--accent);
  }
  .ba-side-img {
    width: 100%;
    max-height: 280px;
    object-fit: contain;
    border-radius: 4px;
    background: #0b0e14;
  }
</style>
