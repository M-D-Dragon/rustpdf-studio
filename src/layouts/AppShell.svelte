<script lang="ts">
  import { onMount } from 'svelte';
  import { appStore } from '$lib/stores/app.svelte';
  import TopBar from './TopBar.svelte';
  import Sidebar from './Sidebar.svelte';
  import StatusBar from './StatusBar.svelte';
  import CommandPalette from '$lib/components/CommandPalette.svelte';
  import JobDrawer from '$lib/components/JobDrawer.svelte';
  import ToastHost from '$lib/components/ToastHost.svelte';
  import type { Snippet } from 'svelte';

  let { children }: { children: Snippet } = $props();

  onMount(() => {
    const onKeydown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        appStore.commandPaletteOpen = !appStore.commandPaletteOpen;
      }
    };
    window.addEventListener('keydown', onKeydown);
    return () => window.removeEventListener('keydown', onKeydown);
  });
</script>

<div class="app-shell">
  <TopBar />
  <div class="app-body">
    <Sidebar />
    <main class="main-workspace">
      {@render children()}
    </main>
  </div>
  <StatusBar />
</div>

<CommandPalette />
<JobDrawer />
<ToastHost />

<style>
  .app-shell {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    background: var(--bg-canvas);
  }

  .app-body {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .main-workspace {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 24px 28px 36px;
  }

  @media (max-width: 760px) {
    .main-workspace {
      padding: 16px;
    }
  }
</style>
