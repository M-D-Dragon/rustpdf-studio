<script lang="ts">
  import {
    ArrowLeftRight,
    AudioLines,
    Clapperboard,
    Combine,
    Eraser,
    FileCode2,
    FilePlus2,
    FileSpreadsheet,
    FileText,
    Film,
    FolderArchive,
    FolderKanban,
    GitCompare,
    ImageDown,
    Layers,
    LayoutGrid,
    Lock,
    Minimize2,
    PenTool,
    Scaling,
    ScanText,
    Scissors,
    ShieldCheck,
    SlidersHorizontal,
    Sparkles,
    Stamp,
    VolumeX,
    Wrench,
  } from 'lucide-svelte';

  let { name, size = 18 }: { name: string; size?: number } = $props();

  const iconMap: Record<string, any> = {
    ArrowLeftRight,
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
    FolderArchive,
    FolderKanban,
    GitCompare,
    Lock,
    Eraser,
    PenTool,
    Scaling,
    Film,
    ShieldCheck,
    Sparkles,
    VolumeX,
  };

  let IconComponent = $derived(iconMap[name] ?? Wrench);
</script>

<IconComponent {size} strokeWidth={1.75} />
