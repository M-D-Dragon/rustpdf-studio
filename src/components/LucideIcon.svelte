<script lang="ts">
  import {
    AudioLines,
    Clapperboard,
    Combine,
    Eraser,
    FileCode2,
    FilePlus2,
    FileSpreadsheet,
    FileText,
    FolderKanban,
    ImageDown,
    Layers,
    LayoutGrid,
    Lock,
    Minimize2,
    PenTool,
    ScanText,
    Scissors,
    SlidersHorizontal,
    Stamp,
    Wrench,
  } from 'lucide-svelte';

  let { name, size = 18 }: { name: string; size?: number } = $props();

  const iconMap: Record<string, any> = {
    Combine,
    Scissors,
    Layers,
    Minimize2,
    ImageDown,
    FilePlus2,
    FileText,
    Stamp,
    SlidersHorizontal,
    LayoutGrid,
    ScanText,
    AudioLines,
    Clapperboard,
    FileSpreadsheet,
    FileCode2,
    FolderKanban,
    Lock,
    Eraser,
    PenTool,
  };

  let IconComponent = $derived(iconMap[name] ?? Wrench);
</script>

<IconComponent {size} strokeWidth={1.75} />
