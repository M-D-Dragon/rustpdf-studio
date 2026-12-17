import type { Component } from 'svelte';

export type LazyViewLoader = () => Promise<{ default: Component<any> }>;

/**
 * Lazy module view registry: views are code-split and imported only when the user opens a tool.
 */
const pdfLoader: LazyViewLoader = () => import('$lib/modules/pdf/PdfWorkbench.svelte');
const pdfConvertLoader: LazyViewLoader = () => import('$lib/modules/pdf/PdfConverterWorkbench.svelte');
const mergeStudioLoader: LazyViewLoader = () => import('$lib/modules/merge/MergeStudioWorkbench.svelte');
const imageLoader: LazyViewLoader = () => import('$lib/modules/image/ImageWorkbench.svelte');
const mediaLoader: LazyViewLoader = () => import('$lib/modules/media/MediaWorkbench.svelte');
const officeLoader: LazyViewLoader = () => import('$lib/modules/office/OfficeWorkbench.svelte');
const archiveLoader: LazyViewLoader = () => import('$lib/modules/archive/ArchiveWorkbench.svelte');

const toolViewLoaders: Record<string, LazyViewLoader> = {
  // PDF separated workbenches
  'merge.studio': mergeStudioLoader,
  'pdf.convert': pdfConvertLoader,
  'pdf.merge': pdfLoader,
  'pdf.split': pdfLoader,
  'pdf.organize': pdfLoader,
  'pdf.compress': pdfLoader,
  'pdf.to_images': pdfLoader,
  'pdf.from_images': pdfLoader,
  'pdf.watermark': pdfLoader,
  'pdf.security': pdfLoader,
  'pdf.redact': pdfLoader,
  'pdf.sign': pdfLoader,
  'pdf.metadata': pdfLoader,
  'pdf.export_text': pdfLoader,
  'pdf.extract_images': pdfLoader,
  'pdf.compare': pdfLoader,

  // Video separated workbenches
  'video.compress': mediaLoader,
  'video.convert': mediaLoader,
  'video.trim': mediaLoader,
  'video.resize': mediaLoader,
  'video.edit': mediaLoader,
  'video.gif': mediaLoader,
  'video.frames': mediaLoader,
  'video.extract_audio': mediaLoader,
  'video.merge': mediaLoader,
  'video.mute': mediaLoader,
  'video.enhance': mediaLoader,
  'video.subtitles': mediaLoader,
  'media.video': mediaLoader,

  // Audio separated workbenches
  'audio.convert': mediaLoader,
  'audio.trim': mediaLoader,
  'audio.effects': mediaLoader,
  'audio.merge': mediaLoader,
  'media.audio': mediaLoader,

  // Image separated workbenches
  'image.convert': imageLoader,
  'image.resize': imageLoader,
  'image.filters': imageLoader,
  'image.collage': imageLoader,
  'image.remove_bg': imageLoader,
  'image.ocr': imageLoader,
  'image.transform': imageLoader,

  // Office separated workbenches
  'office.csv': officeLoader,
  'office.markdown': officeLoader,
  'office.suite': officeLoader,
  'office.pdfa': officeLoader,
  'office.convert': officeLoader,

  // LaTeX, Batch & Archives
  'latex.studio': () => import('$lib/modules/latex/LatexStudio.svelte'),
  'batch.queue': () => import('$lib/modules/batch/BatchWorkbench.svelte'),
  'storage.zip_extract': archiveLoader,
};

export function resolveToolViewLoader(toolId: string): LazyViewLoader {
  return (
    toolViewLoaders[toolId] ??
    (() => import('$lib/modules/shared/ModuleWorkbenchStub.svelte'))
  );
}
