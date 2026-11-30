<script lang="ts">
  import { onMount } from 'svelte';
  import { open } from '@tauri-apps/plugin-dialog';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { ArrowUp, ArrowDown, Trash2, FileUp } from 'lucide-svelte';

  let {
    files = $bindable<string[]>([]),
    multiple = true,
    label = 'Glissez vos fichiers ici',
    extensions = ['pdf'],
    onchanged,
  }: {
    files?: string[];
    multiple?: boolean;
    label?: string;
    extensions?: string[];
    onchanged?: (files: string[]) => void;
  } = $props();

  let dragging = $state(false);

  onMount(() => {
    let unlisten: (() => void) | null = null;
    try {
      void getCurrentWebview()
        .onDragDropEvent((event) => {
          if (event.payload.type === 'enter' || event.payload.type === 'over') {
            dragging = true;
          } else if (event.payload.type === 'leave') {
            dragging = false;
          } else if (event.payload.type === 'drop') {
            dragging = false;
            const dropped = event.payload.paths.filter((p) => {
              const ext = p.split('.').pop()?.toLowerCase() ?? '';
              return extensions.some((allowed) => allowed.toLowerCase() === ext);
            });
            if (dropped.length > 0) {
              files = multiple ? [...files, ...dropped] : [dropped[0]];
              onchanged?.(files);
            }
          }
        })
        .then((fn) => {
          unlisten = fn;
        });
    } catch {
      // Non-Tauri browser preview fallback
    }
    return () => {
      unlisten?.();
    };
  });

  async function pick() {
    const selected = await open({
      multiple,
      filters: [{ name: label, extensions }],
    });
    if (!selected) return;
    const list = Array.isArray(selected) ? selected : [selected];
    files = multiple ? [...files, ...list] : [list[0]];
    onchanged?.(files);
  }

  function move(idx: number, dir: -1 | 1) {
    const next = idx + dir;
    if (next < 0 || next >= files.length) return;
    const copy = [...files];
    [copy[idx], copy[next]] = [copy[next], copy[idx]];
    files = copy;
    onchanged?.(files);
  }

  function remove(idx: number) {
    files = files.filter((_, i) => i !== idx);
    onchanged?.(files);
  }

  function baseName(p: string) {
    return p.split(/[/\\]/).pop() ?? p;
  }
</script>

<div class="picker-wrap">
  <button type="button" class="drop-btn" class:dragging onclick={pick}>
    <span class="drop-ico">
      <FileUp size={24} />
    </span>
    <strong class="drop-title">{label}</strong>
    <span class="hint">ou cliquez pour parcourir votre ordinateur</span>
    <div class="ext-pills">
      {#each extensions.slice(0, 8) as ext}
        <span class="ext-pill">{ext.toUpperCase()}</span>
      {/each}
    </div>
  </button>

  {#if files.length > 0}
    <ul class="file-list">
      {#each files as f, i (f + i)}
        <li class="file-row">
          <span class="file-idx tabular-nums">{i + 1}</span>
          <div class="file-info">
            <span class="file-name">{baseName(f)}</span>
            <span class="file-path font-mono">{f}</span>
          </div>
          {#if multiple && files.length > 1}
            <button type="button" class="mini-btn" title="Monter" onclick={() => move(i, -1)}>
              <ArrowUp size={13} />
            </button>
            <button type="button" class="mini-btn" title="Descendre" onclick={() => move(i, 1)}>
              <ArrowDown size={13} />
            </button>
          {/if}
          <button type="button" class="mini-btn danger" title="Retirer" onclick={() => remove(i)}>
            <Trash2 size={13} />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .picker-wrap {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .drop-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 26px 18px;
    border-radius: var(--radius-lg);
    border: 1.5px dashed var(--border-strong);
    background: var(--bg-input);
    text-align: center;
    color: var(--text-primary);
    transition: border-color var(--transition-fast), background var(--transition-fast);
  }

  .drop-btn:hover,
  .drop-btn.dragging {
    border-color: var(--accent);
    background: var(--bg-elevated);
  }

  .drop-ico {
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--accent);
    margin-bottom: 2px;
  }

  .drop-title {
    font-size: 14.5px;
    font-weight: 600;
  }

  .hint {
    font-size: 12px;
    color: var(--text-muted);
  }

  .ext-pills {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    margin-top: 4px;
  }

  .ext-pill {
    padding: 3px 9px;
    border-radius: 6px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 11px;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .file-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .file-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }

  .file-idx {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 11px;
    font-weight: 700;
    flex-shrink: 0;
  }

  .file-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .file-name {
    font-size: 13px;
    font-weight: 500;
  }

  .file-path {
    font-size: 11px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .mini-btn {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    color: var(--text-secondary);
  }

  .mini-btn:hover {
    background: var(--bg-card-hover);
    color: var(--text-primary);
  }

  .mini-btn.danger:hover {
    color: var(--danger);
  }
</style>
