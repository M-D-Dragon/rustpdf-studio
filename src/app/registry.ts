import type { Component } from 'svelte';

export type LazyViewLoader = () => Promise<{ default: Component<any> }>;

/**
 * Lazy module view registry: views are code-split and imported only when the user opens a tool.
 */
const pdfLoader: LazyViewLoader = () => import('$lib/modules/pdf/PdfWorkbench.svelte');
const imageLoader: LazyViewLoader = () => import('$lib/modules/image/ImageWorkbench.svelte');
const mediaLoader: LazyViewLoader = () => import('$lib/modules/media/MediaWorkbench.svelte');

const toolViewLoaders: Record<string, LazyViewLoader> = {
  'pdf.merge': pdfLoader,
  'pdf.split': pdfLoader,
  'pdf.organize': pdfLoader,
  'pdf.compress': pdfLoader,
  'pdf.to_images': pdfLoader,
  'pdf.from_images': pdfLoader,
  'pdf.metadata': pdfLoader,
  'pdf.watermark': pdfLoader,
  'pdf.security': pdfLoader,
  'pdf.redact': pdfLoader,
  'pdf.sign': pdfLoader,
  'image.transform': imageLoader,
  'image.collage': imageLoader,
  'image.ocr': imageLoader,
  'media.audio': mediaLoader,
  'media.video': mediaLoader,
  'office.convert': () => import('$lib/modules/office/OfficeWorkbench.svelte'),
  'latex.studio': () => import('$lib/modules/latex/LatexStudio.svelte'),
  'batch.queue': () => import('$lib/modules/batch/BatchWorkbench.svelte'),
};

export function resolveToolViewLoader(toolId: string): LazyViewLoader {
  return (
    toolViewLoaders[toolId] ??
    (() => import('$lib/modules/shared/ModuleWorkbenchStub.svelte'))
  );
}
