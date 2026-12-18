<script lang="ts" module>
  export interface OrganizedMediaItem {
    id: string;
    path: string;
    fileName: string;
    label: string;
    rotateDeg: number;
    thumbUrl?: string;
    width?: number;
    height?: number;
    detail?: string;
  }
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { open } from '@tauri-apps/plugin-dialog';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { api } from '$lib/services/tauri';
  import {
    ArrowLeft,
    ArrowRight,
    ArrowUpDown,
    Eye,
    FileUp,
    Film,
    Music2,
    RotateCw,
    Sparkles,
    Star,
    Trash2,
  } from 'lucide-svelte';

  let {
    mode = 'image',
    files = $bindable<string[]>([]),
    items = $bindable<OrganizedMediaItem[]>([]),
    extensions = ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tif', 'tiff'],
    label = 'Glissez vos fichiers ici (1–10+)',
    pageMode = 'a4',
    marginPt = 24,
    collageLayout = 'grid',
    collageColumns = 3,
    collageSpacing = 14,
    allowLabelEdit = true,
    allowRotate = false,
    showLayoutPreview = true,
    onchanged,
  }: {
    mode?: 'image' | 'pdf' | 'video' | 'audio';
    files?: string[];
    items?: OrganizedMediaItem[];
    extensions?: string[];
    label?: string;
    pageMode?: string;
    marginPt?: number;
    collageLayout?: 'grid' | 'vertical' | 'horizontal';
    collageColumns?: number;
    collageSpacing?: number;
    allowLabelEdit?: boolean;
    allowRotate?: boolean;
    showLayoutPreview?: boolean;
    onchanged?: (files: string[], items: OrganizedMediaItem[]) => void;
  } = $props();

  const naturalCollator = new Intl.Collator(undefined, {
    numeric: true,
    sensitivity: 'base',
  });

  let draggingDrop = $state(false);
  let dragIndex = $state<number | null>(null);
  let dragOverIndex = $state<number | null>(null);
  let pointerDragging = $state(false);
  let pointerStartX = 0;
  let pointerStartY = 0;
  let ghostX = $state(0);
  let ghostY = $state(0);
  let previewIndex = $state(0);
  let autoNaturalSort = $state(true);
  let uidCounter = 0;

  function baseName(p: string): string {
    return p.split(/[/\\]/).pop() ?? p;
  }

  function makeItem(path: string): OrganizedMediaItem {
    uidCounter += 1;
    return {
      id: `${uidCounter}_${path}`,
      path,
      fileName: baseName(path),
      label: '',
      rotateDeg: 0,
    };
  }

  function syncFilesFromItems(nextItems: OrganizedMediaItem[]) {
    items = nextItems;
    files = nextItems.map((it) => it.path);
    if (previewIndex >= nextItems.length) {
      previewIndex = Math.max(0, nextItems.length - 1);
    }
    onchanged?.(files, nextItems);
  }

  function normPath(p: string): string {
    return p.replace(/^\\\\\?\\/, '').replace(/\\/g, '/').toLowerCase();
  }

  async function hydrateThumbnails(pathsToLoad: string[]) {
    if (pathsToLoad.length === 0) return;
    if (mode === 'image') {
      const CHUNK = 6;
      for (let start = 0; start < pathsToLoad.length; start += CHUNK) {
        const chunk = pathsToLoad.slice(start, start + CHUNK);
        try {
          const res = await api.imageThumbnails(chunk, 240);
          const byPath = new Map(res.map((r) => [normPath(r.path), r]));
          items = items.map((it) => {
            const hit = byPath.get(normPath(it.path));
            return hit
              ? {
                  ...it,
                  thumbUrl: hit.dataUrl,
                  width: hit.width,
                  height: hit.height,
                  detail: `${hit.width}×${hit.height} px`,
                }
              : it;
          });
        } catch {
          // Ignore preview error for unreadable single images
        }
      }
    } else if (mode === 'pdf') {
      for (const p of pathsToLoad) {
        try {
          const pv = await api.pdfPreviewPage(p, 1, 76);
          const key = normPath(p);
          items = items.map((it) =>
            normPath(it.path) === key
              ? {
                  ...it,
                  thumbUrl: pv.dataUrl,
                  detail: `${pv.totalPages} page(s)`,
                }
              : it
          );
        } catch {
          // Non-fatal
        }
      }
    } else {
      for (const p of pathsToLoad) {
        try {
          const mi = await api.mediaProbe(p);
          const vStream = mi.streams.find((s) => s.codecType === 'video');
          const resTxt = vStream?.width && vStream?.height ? `${vStream.width}×${vStream.height}` : '';
          const key = normPath(p);
          items = items.map((it) =>
            normPath(it.path) === key
              ? {
                  ...it,
                  detail: `${mi.durationSec.toFixed(1)}s${resTxt ? ` · ${resTxt}` : ''}`,
                }
              : it
          );
        } catch {
          // Non-fatal
        }
      }
    }
  }

  // Keep items synchronized if caller resets files externally
  $effect(() => {
    const extFiles = files;
    if (extFiles.length === 0 && items.length > 0) {
      items = [];
      previewIndex = 0;
    } else if (extFiles.length > 0 && items.length === 0) {
      const built = extFiles.map(makeItem);
      items = built;
      void hydrateThumbnails(extFiles);
    }
  });

  function addPaths(newPaths: string[]) {
    if (!newPaths.length) return;
    let combined = [...items, ...newPaths.map(makeItem)];
    if (autoNaturalSort) {
      combined.sort((a, b) => naturalCollator.compare(a.fileName, b.fileName));
    }
    syncFilesFromItems(combined);
    void hydrateThumbnails(newPaths);
  }

  onMount(() => {
    let unlisten: (() => void) | null = null;
    try {
      void getCurrentWebview()
        .onDragDropEvent((event) => {
          if (event.payload.type === 'enter' || event.payload.type === 'over') {
            draggingDrop = true;
          } else if (event.payload.type === 'leave') {
            draggingDrop = false;
          } else if (event.payload.type === 'drop') {
            draggingDrop = false;
            const dropped = event.payload.paths.filter((p) => {
              const ext = p.split('.').pop()?.toLowerCase() ?? '';
              return extensions.some((allowed) => allowed.toLowerCase() === ext);
            });
            addPaths(dropped);
          }
        })
        .then((fn) => {
          unlisten = fn;
        });
    } catch {
      // Browser fallback
    }
    return () => {
      unlisten?.();
    };
  });

  async function pick() {
    const selected = await open({
      multiple: true,
      filters: [{ name: label, extensions }],
    });
    if (!selected) return;
    const list = Array.isArray(selected) ? selected : [selected];
    addPaths(list);
  }

  function sortNatural() {
    const sorted = [...items].sort((a, b) => naturalCollator.compare(a.fileName, b.fileName));
    syncFilesFromItems(sorted);
  }

  function sortAlpha() {
    const sorted = [...items].sort((a, b) => a.fileName.localeCompare(b.fileName));
    syncFilesFromItems(sorted);
  }

  function reverseOrder() {
    syncFilesFromItems([...items].reverse());
  }

  function moveItem(idx: number, dir: -1 | 1) {
    const target = idx + dir;
    if (target < 0 || target >= items.length) return;
    const copy = [...items];
    [copy[idx], copy[target]] = [copy[target], copy[idx]];
    syncFilesFromItems(copy);
  }

  function promoteToFirst(idx: number) {
    if (idx <= 0 || idx >= items.length) return;
    const copy = [...items];
    const [picked] = copy.splice(idx, 1);
    copy.unshift(picked);
    previewIndex = 0;
    syncFilesFromItems(copy);
  }

  function rotateItem(idx: number) {
    const copy = items.map((it, i) =>
      i === idx ? { ...it, rotateDeg: (it.rotateDeg + 90) % 360 } : it
    );
    syncFilesFromItems(copy);
  }

  function updateLabel(idx: number, value: string) {
    items = items.map((it, i) => (i === idx ? { ...it, label: value } : it));
    onchanged?.(files, items);
  }

  function autoNumberLabels() {
    items = items.map((it, i) => ({ ...it, label: `Page ${i + 1}` }));
    onchanged?.(files, items);
  }

  function removeItem(idx: number) {
    syncFilesFromItems(items.filter((_, i) => i !== idx));
  }

  function clearAll() {
    syncFilesFromItems([]);
  }

  function startPointerDrag(e: PointerEvent, idx: number) {
    if (e.button !== 0) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('button:not(.card-thumb), input, textarea, select, label')) return;
    dragIndex = idx;
    dragOverIndex = idx;
    pointerStartX = e.clientX;
    pointerStartY = e.clientY;
    ghostX = e.clientX;
    ghostY = e.clientY;
    pointerDragging = false;

    const onMove = (ev: PointerEvent) => {
      const dx = ev.clientX - pointerStartX;
      const dy = ev.clientY - pointerStartY;
      if (!pointerDragging && Math.hypot(dx, dy) > 6) {
        pointerDragging = true;
      }
      if (!pointerDragging) return;
      ev.preventDefault();
      ghostX = ev.clientX;
      ghostY = ev.clientY;
      const under = document.elementsFromPoint(ev.clientX, ev.clientY);
      const cardEl = under.find((el) => el instanceof HTMLElement && el.dataset.orgIndex !== undefined) as HTMLElement | undefined;
      if (cardEl && cardEl.dataset.orgIndex !== undefined) {
        dragOverIndex = Number(cardEl.dataset.orgIndex);
      }
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
      if (pointerDragging && dragIndex !== null && dragOverIndex !== null && dragIndex !== dragOverIndex) {
        const copy = [...items];
        const [moved] = copy.splice(dragIndex, 1);
        copy.splice(dragOverIndex, 0, moved);
        previewIndex = dragOverIndex;
        syncFilesFromItems(copy);
      }
      pointerDragging = false;
      dragIndex = null;
      dragOverIndex = null;
    };

    window.addEventListener('pointermove', onMove, { passive: false });
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
  }

  let activePreviewItem = $derived(items[previewIndex] ?? items[0] ?? null);

  let previewSheetStyle = $derived.by(() => {
    const padPct = Math.min(18, Math.max(2, (marginPt / 595) * 100));
    if (pageMode === 'letter') {
      return `aspect-ratio: 612 / 792; padding: ${padPct}%;`;
    }
    if (pageMode === 'fit' && activePreviewItem?.width && activePreviewItem?.height) {
      const rotated = activePreviewItem.rotateDeg % 180 === 90;
      const w = rotated ? activePreviewItem.height : activePreviewItem.width;
      const h = rotated ? activePreviewItem.width : activePreviewItem.height;
      return `aspect-ratio: ${w} / ${h}; padding: ${padPct}%;`;
    }
    return `aspect-ratio: 595 / 842; padding: ${padPct}%;`;
  });
</script>

<div class="org-wrap">
  <div class="drop-bar">
    <button type="button" class="drop-btn" class:dragging={draggingDrop} onclick={pick}>
      <span class="drop-ico">
        <FileUp size={22} />
      </span>
      <strong class="drop-title">{label}</strong>
      <span class="hint">
        Glissez ou parcourez · Glissez les cartes ci-dessous pour réorganiser l'ordre (ex: 1 → 10)
      </span>
      <div class="ext-pills">
        {#each extensions.slice(0, 8) as ext}
          <span class="ext-pill">{ext.toUpperCase()}</span>
        {/each}
      </div>
    </button>
  </div>

  {#if items.length > 0}
    <div class="org-toolbar">
      <div class="tb-left">
        <span class="count-pill tabular-nums">{items.length} élément(s)</span>
        <label class="auto-sort-toggle">
          <input type="checkbox" bind:checked={autoNaturalSort} />
          <span>Tri auto 1→10 à l'ajout</span>
        </label>
      </div>
      <div class="tb-actions">
        <button type="button" class="btn btn-secondary btn-xs" onclick={sortNatural}>
          <ArrowUpDown size={13} /> Trier 1 → 10
        </button>
        <button type="button" class="btn btn-secondary btn-xs" onclick={sortAlpha}>
          A → Z
        </button>
        <button type="button" class="btn btn-secondary btn-xs" onclick={reverseOrder}>
          Inverser
        </button>
        {#if allowLabelEdit}
          <button type="button" class="btn btn-secondary btn-xs" onclick={autoNumberLabels}>
            <Sparkles size={13} /> Nommer Page 1..N
          </button>
        {/if}
        <button type="button" class="btn btn-secondary btn-xs danger-txt" onclick={clearAll}>
          Tout vider
        </button>
      </div>
    </div>

    <div class="org-split" class:no-preview={!showLayoutPreview}>
      <div class="cards-grid">
        {#each items as item, i (item.id)}
          <div
            class="org-card"
            class:is-first={i === 0}
            class:is-selected={i === previewIndex}
            class:is-dragging={pointerDragging && dragIndex === i}
            class:drag-over={pointerDragging && dragOverIndex === i && dragIndex !== i}
            data-org-index={i}
            role="listitem"
            onpointerdown={(e) => startPointerDrag(e, i)}
          >
            <div class="card-head">
              <span class="order-badge tabular-nums" class:first={i === 0}>
                {i === 0 ? (mode === 'video' || mode === 'audio' ? '#1 Début' : 'Page 1') : `#${i + 1}`}
              </span>
              <div class="card-tools">
                {#if i > 0}
                  <button
                    type="button"
                    class="mini"
                    title="Définir comme 1ère page"
                    onclick={(e) => {
                      e.stopPropagation();
                      promoteToFirst(i);
                    }}
                  >
                    <Star size={11} />
                  </button>
                {/if}
                <button
                  type="button"
                  class="mini"
                  title="Monter"
                  disabled={i === 0}
                  onclick={(e) => {
                    e.stopPropagation();
                    moveItem(i, -1);
                  }}
                >
                  <ArrowLeft size={11} />
                </button>
                <button
                  type="button"
                  class="mini"
                  title="Descendre"
                  disabled={i === items.length - 1}
                  onclick={(e) => {
                    e.stopPropagation();
                    moveItem(i, 1);
                  }}
                >
                  <ArrowRight size={11} />
                </button>
                {#if allowRotate && mode === 'image'}
                  <button
                    type="button"
                    class="mini"
                    title="Pivoter +90°"
                    onclick={(e) => {
                      e.stopPropagation();
                      rotateItem(i);
                    }}
                  >
                    <RotateCw size={11} />
                  </button>
                {/if}
                <button
                  type="button"
                  class="mini danger"
                  title="Supprimer"
                  onclick={(e) => {
                    e.stopPropagation();
                    removeItem(i);
                  }}
                >
                  <Trash2 size={11} />
                </button>
              </div>
            </div>

            <button
              type="button"
              class="card-thumb"
              title="Prévisualiser cet élément"
              onclick={() => (previewIndex = i)}
            >
              {#if item.thumbUrl}
                <img
                  src={item.thumbUrl}
                  alt={item.fileName}
                  style="transform: rotate({item.rotateDeg}deg)"
                />
              {:else if mode === 'video'}
                <div class="media-placeholder"><Film size={24} /></div>
              {:else if mode === 'audio'}
                <div class="media-placeholder"><Music2 size={24} /></div>
              {:else}
                <div class="media-placeholder tabular-nums">#{i + 1}</div>
              {/if}
              {#if item.rotateDeg > 0}
                <span class="rot-pill tabular-nums">{item.rotateDeg}°</span>
              {/if}
            </button>

            <div class="card-meta">
              <div class="card-filename" title={item.fileName}>{item.fileName}</div>
              {#if item.detail}
                <div class="card-detail tabular-nums">{item.detail}</div>
              {/if}
              {#if allowLabelEdit}
                <input
                  class="card-label-input"
                  type="text"
                  placeholder="Nom / titre (optionnel)"
                  value={item.label}
                  onclick={(e) => e.stopPropagation()}
                  oninput={(e) => updateLabel(i, (e.currentTarget as HTMLInputElement).value)}
                />
              {/if}
            </div>
          </div>
        {/each}
      </div>

      {#if showLayoutPreview && activePreviewItem}
        <aside class="preview-pane">
          <div class="pv-head">
            <span class="pv-title">
              <Eye size={15} />
              Aperçu {previewIndex === 0 ? '1ère Page' : `Page ${previewIndex + 1}`} / {items.length}
            </span>
            <div class="pv-pager">
              <button
                type="button"
                class="mini"
                disabled={previewIndex <= 0}
                onclick={() => (previewIndex = Math.max(0, previewIndex - 1))}
              >
                <ArrowLeft size={12} />
              </button>
              <span class="tabular-nums">{previewIndex + 1}/{items.length}</span>
              <button
                type="button"
                class="mini"
                disabled={previewIndex >= items.length - 1}
                onclick={() => (previewIndex = Math.min(items.length - 1, previewIndex + 1))}
              >
                <ArrowRight size={12} />
              </button>
            </div>
          </div>

          {#if mode === 'image' && pageMode === 'collage'}
            <div
              class="collage-preview-stage"
              style="
                grid-template-columns: repeat({collageLayout === 'vertical'
                  ? 1
                  : collageLayout === 'horizontal'
                    ? items.length
                    : Math.min(collageColumns, items.length)}, minmax(0, 1fr));
                gap: {Math.max(2, Math.min(10, Math.round(collageSpacing / 3)))}px;
              "
            >
              {#each items.slice(0, 16) as item, idx}
                <div class="cp-cell" title={item.label || item.fileName}>
                  {#if item.thumbUrl}
                    <img
                      src={item.thumbUrl}
                      alt={item.fileName}
                      style="transform: rotate({item.rotateDeg}deg)"
                    />
                  {:else}
                    <span>{idx + 1}</span>
                  {/if}
                </div>
              {/each}
            </div>
            <p class="pv-caption">
              Fusion {collageLayout === 'vertical'
                ? 'verticale (1 colonne)'
                : collageLayout === 'horizontal'
                  ? 'horizontale (1 ligne)'
                  : `grille (${collageColumns} col.)`} · {items.length} image(s)
            </p>
          {:else}
            <div class="sheet-stage">
              <div class="pdf-sheet" style={previewSheetStyle}>
                {#if activePreviewItem.label.trim()}
                  <div class="sheet-label">{activePreviewItem.label}</div>
                {/if}
                <div class="sheet-img-box">
                  {#if activePreviewItem.thumbUrl}
                    <img
                      src={activePreviewItem.thumbUrl}
                      alt={activePreviewItem.fileName}
                      style="transform: rotate({activePreviewItem.rotateDeg}deg)"
                    />
                  {:else}
                    <div class="sheet-empty">
                      <strong>{activePreviewItem.fileName}</strong>
                      <span>{activePreviewItem.detail ?? 'Élément prêt'}</span>
                    </div>
                  {/if}
                </div>
              </div>
            </div>
            <p class="pv-caption">
              Ordre : {items
                .slice(0, 4)
                .map((x, idx) => `${idx + 1}.${x.label || x.fileName}`)
                .join(' → ')}{items.length > 4 ? ` … (+${items.length - 4})` : ''}
            </p>
          {/if}
        </aside>
      {/if}
    </div>
  {/if}
  {#if pointerDragging && dragIndex !== null && items[dragIndex]}
    <div
      class="drag-ghost"
      style="left: {ghostX + 14}px; top: {ghostY + 14}px;"
    >
      <span class="ghost-idx">#{dragIndex + 1}</span>
      <span>{items[dragIndex].label || items[dragIndex].fileName}</span>
      {#if dragOverIndex !== null && dragOverIndex !== dragIndex}
        <span class="ghost-arrow">→ #{dragOverIndex + 1}</span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .drag-ghost {
    position: fixed;
    z-index: 9999;
    pointer-events: none;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-size: 12.5px;
    font-weight: 600;
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.35);
  }
  .ghost-idx {
    padding: 1px 6px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.22);
  }
  .ghost-arrow {
    font-weight: 700;
  }
  :global(.org-card) {
    cursor: grab;
    user-select: none;
  }
  :global(.org-card.is-dragging) {
    opacity: 0.42;
    cursor: grabbing;
  }
  .org-wrap {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .drop-btn {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 20px 16px;
    border-radius: var(--radius-lg);
    border: 1.5px dashed var(--border-strong);
    background: var(--bg-soft);
    cursor: pointer;
    transition: all 0.2s ease-out;
  }

  .drop-btn:hover,
  .drop-btn.dragging {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .drop-ico {
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-md);
    background: var(--bg-card);
    color: var(--accent);
    border: 1px solid var(--border);
  }

  .drop-title {
    font-size: 13.5px;
    color: var(--text-primary);
  }

  .hint {
    font-size: 11.5px;
    color: var(--text-secondary);
    text-align: center;
  }

  .ext-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 2px;
  }

  .ext-pill {
    font-size: 10px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--bg-card);
    color: var(--text-muted);
    border: 1px solid var(--border);
  }

  .org-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    padding: 8px 12px;
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }

  .tb-left,
  .tb-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .count-pill {
    font-size: 12px;
    font-weight: 700;
    color: var(--accent);
  }

  .auto-sort-toggle {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .danger-txt {
    color: var(--danger);
  }

  .org-split {
    display: grid;
    grid-template-columns: minmax(0, 1.55fr) minmax(240px, 1fr);
    gap: 14px;
    align-items: start;
  }

  .org-split.no-preview {
    grid-template-columns: 1fr;
  }

  @media (max-width: 820px) {
    .org-split {
      grid-template-columns: 1fr;
    }
  }

  .cards-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 10px;
  }

  .org-card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    background: var(--bg-soft);
    cursor: grab;
    transition: all 0.16s ease-out;
  }

  .org-card:hover {
    border-color: var(--accent);
    transform: translateY(-1px);
  }

  .org-card.is-selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }

  .org-card.drag-over {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
  }

  .order-badge {
    font-size: 10.5px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 999px;
    background: var(--bg-card);
    color: var(--text-secondary);
    border: 1px solid var(--border);
  }

  .order-badge.first {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent);
  }

  .card-tools {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .mini {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    color: var(--text-secondary);
    cursor: pointer;
  }

  .mini:hover:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
  }

  .mini:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  .mini.danger:hover:not(:disabled) {
    border-color: var(--danger);
    color: var(--danger);
  }

  .card-thumb {
    width: 100%;
    padding: 0;
    cursor: pointer;
    position: relative;
    height: 98px;
    border-radius: var(--radius-sm);
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    display: grid;
    place-items: center;
    overflow: hidden;
  }

  .card-thumb img {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    transition: transform 0.2s ease-out;
  }

  .media-placeholder {
    color: var(--text-muted);
    font-weight: 700;
  }

  .rot-pill {
    position: absolute;
    bottom: 4px;
    right: 4px;
    font-size: 9.5px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 4px;
    background: rgba(15, 23, 42, 0.8);
    color: #fff;
  }

  .card-meta {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .card-filename {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .card-detail {
    font-size: 10px;
    color: var(--text-muted);
  }

  .card-label-input {
    width: 100%;
    font-size: 11px;
    padding: 4px 6px;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    color: var(--text-primary);
  }

  .preview-pane {
    position: sticky;
    top: 12px;
    padding: 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    background: var(--bg-elevated);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .pv-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .pv-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .pv-pager {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .sheet-stage {
    display: flex;
    justify-content: center;
    padding: 8px;
    background: var(--bg-soft);
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
  }

  .pdf-sheet {
    width: 100%;
    max-width: 240px;
    background: #ffffff;
    color: #111827;
    border-radius: 4px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.28);
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow: hidden;
  }

  .sheet-label {
    font-size: 10.5px;
    font-weight: 700;
    color: #1e293b;
    border-bottom: 1px solid #e2e8f0;
    padding-bottom: 3px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sheet-img-box {
    flex: 1;
    min-height: 0;
    display: grid;
    place-items: center;
    overflow: hidden;
  }

  .sheet-img-box img {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
  }

  .sheet-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    text-align: center;
    padding: 8px;
  }

  .collage-preview-stage {
    display: grid;
    padding: 10px;
    border-radius: var(--radius-sm);
    background: #13161d;
    border: 1px solid var(--border-subtle);
    max-height: 300px;
    overflow: auto;
  }

  .cp-cell {
    background: rgba(255, 255, 255, 0.04);
    border-radius: 3px;
    min-height: 44px;
    display: grid;
    place-items: center;
    overflow: hidden;
    color: #94a3b8;
    font-size: 11px;
  }

  .cp-cell img {
    width: 100%;
    height: auto;
    max-height: 92px;
    object-fit: contain;
  }

  .pv-caption {
    margin: 0;
    font-size: 11px;
    color: var(--text-secondary);
    line-height: 1.4;
  }
</style>
