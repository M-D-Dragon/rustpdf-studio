import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export type ModuleCategory = 'pdf' | 'image' | 'media' | 'office' | 'latex' | 'projects';
export type AvailabilityState = 'ready' | 'missing_dependency' | 'planned';
export type JobStatus = 'pending' | 'running' | 'completed' | 'cancelled' | 'failed';

export interface ToolModuleDescriptor {
  id: string;
  name: string;
  description: string;
  category: ModuleCategory;
  icon: string;
  dependencies: string[];
  backendCommands: string[];
  availability: AvailabilityState;
  availabilityNote: string | null;
  loaded: boolean;
  featured: boolean;
}

export interface RecentFile {
  id: number;
  fileName: string;
  filePath: string;
  toolId: string;
  fileSize: number;
  processedAt: string;
}

export interface ToolUsageStat {
  toolId: string;
  count: number;
  lastUsedAt: string;
}

export interface ProjectSummary {
  id: string;
  name: string;
  kind: string;
  updatedAt: string;
  createdAt: string;
  versionCount: number;
  assetCount: number;
}

export interface JobRecord {
  id: string;
  toolId: string;
  operationName: string;
  status: JobStatus;
  progress: number;
  message: string;
  errorMessage: string | null;
  startedAt: string;
  finishedAt: string | null;
  outputPath: string | null;
}

export interface DashboardSummary {
  modules: ToolModuleDescriptor[];
  topTools: ToolUsageStat[];
  recentFiles: RecentFile[];
  recentProjects: ProjectSummary[];
  activeJobs: JobRecord[];
}

export interface AppSettings {
  theme: 'dark' | 'light' | string;
  language: string;
  outputDir: string;
  tempDir: string;
  maxFileSizeMb: number;
  maxConcurrentJobs: number;
  autoSaveProjects: boolean;
  autoSaveIntervalSec: number;
  cleanTempOnExit: boolean;
  ffmpegPath: string | null;
  libreofficePath: string | null;
  tectonicPath: string | null;
  tesseractPath: string | null;
}

export interface EngineProbe {
  id: string;
  name: string;
  available: boolean;
  path: string | null;
  version: string | null;
  requiredFor: string;
  installHint: string;
}

export interface SystemDiagnostics {
  appVersion: string;
  osName: string;
  arch: string;
  rustEdition: string;
  sqliteOk: boolean;
  sqliteVersion: string;
  dataDir: string;
  tempDir: string;
  tempDirOk: boolean;
  tempFilesCount: number;
  diskAvailableGb: number;
  diskTotalGb: number;
  engines: EngineProbe[];
  builtinLibraries: string[];
  missingDependencies: string[];
}

export interface BackendErrorPayload {
  code: string;
  message: string;
  hint: string | null;
  recoverable: boolean;
}

export function formatBackendError(err: unknown): string {
  if (typeof err === 'object' && err !== null && 'message' in err) {
    const payload = err as Partial<BackendErrorPayload>;
    return payload.hint ? `${payload.message} — ${payload.hint}` : String(payload.message);
  }
  return err instanceof Error ? err.message : String(err);
}

export interface PdfFileResult {
  outputPath: string;
  outputBytes: number;
  pageCount: number;
}

export interface CompressReport {
  outputPath: string;
  originalBytes: number;
  compressedBytes: number;
  savedPercent: number;
  prunedObjects: number;
}

export interface PdfMetadata {
  title: string;
  author: string;
  subject: string;
  keywords: string;
  creator: string;
  producer: string;
}

export interface PdfInspection {
  fileName: string;
  fileSize: number;
  pdfVersion: string;
  pageCount: number;
  pageSizesPt: [number, number][];
  metadata: PdfMetadata;
}

export interface PdfTextExportResult {
  outputPath: string;
  outputBytes: number;
  preview: string;
}

export interface PdfPreviewPage {
  totalPages: number;
  dataUrl: string;
}

export interface StampOptions {
  pageNumbers: boolean;
  numberPosition?: string | null;
  watermarkText?: string | null;
  watermarkSize?: number | null;
  customText?: string | null;
  customX?: number | null;
  customY?: number | null;
  imagePath?: string | null;
  imageX?: number | null;
  imageY?: number | null;
  imageWidth?: number | null;
  imageHeight?: number | null;
}

export interface ImageTransformOptions {
  outputFormat: string;
  quality?: number | null;
  resizeWidth?: number | null;
  resizeHeight?: number | null;
  keepAspect: boolean;
  crop?: [number, number, number, number] | null;
  rotateDeg?: number | null;
  flipHorizontal: boolean;
  flipVertical: boolean;
  filter?: string | null;
  brightness: number;
  contrast: number;
  saturation: number;
  sharpen: number;
}

export interface ImageOutputInfo {
  outputPath: string;
  outputBytes: number;
  width: number;
  height: number;
}

export interface ProjectVersion {
  id: number;
  projectId: string;
  versionNumber: number;
  note: string;
  contentText: string;
  metadataJson: string;
  createdAt: string;
}

export interface ProjectAsset {
  id: number;
  projectId: string;
  filename: string;
  mimeType: string;
  sha256: string;
  sizeBytes: number;
  createdAt: string;
}

export interface ProjectDetail {
  id: string;
  name: string;
  kind: string;
  contentText: string;
  metadataJson: string;
  createdAt: string;
  updatedAt: string;
  versions: ProjectVersion[];
  assets: ProjectAsset[];
}

export interface MediaStreamInfo {
  codecType: string;
  codecName: string;
  width: number | null;
  height: number | null;
  sampleRate: string | null;
  channels: number | null;
}

export interface MediaInfo {
  fileName: string;
  formatName: string;
  durationSec: number;
  bitRate: number;
  streams: MediaStreamInfo[];
}

export interface AudioOptions {
  operation: string;
  outputFormat: string;
  bitrateKbps?: number | null;
  startSec?: number | null;
  durationSec?: number | null;
  volumeFactor?: number | null;
}

export interface VideoOptions {
  operation: string;
  outputFormat: string;
  crf?: number | null;
  startSec?: number | null;
  durationSec?: number | null;
  targetHeight?: number | null;
  fps?: number | null;
}

export interface OfficeConversionResult {
  outputPath: string;
  outputBytes: number;
  engineUsed: string;
  notes: string | null;
}

export interface OfficeEnginesStatus {
  nativeRustReady: boolean;
  libreofficeAvailable: boolean;
  libreofficePath: string | null;
}

export interface LatexEngineStatus {
  available: boolean;
  preferred: string | null;
  tectonicPath: string | null;
  pdflatexPath: string | null;
  xelatexPath: string | null;
  installHint: string;
}

export interface LatexTemplate {
  id: string;
  name: string;
  category: string;
  description: string;
  source: string;
}

export interface LatexDiagnosticLine {
  line: number | null;
  severity: string;
  message: string;
}

export interface LatexCompileResult {
  success: boolean;
  engineUsed: string;
  outputPdfPath: string | null;
  outputBytes: number;
  log: string;
  diagnostics: LatexDiagnosticLine[];
}

export const api = {
  getModules: () => invoke<ToolModuleDescriptor[]>('get_modules'),
  loadModule: (id: string) => invoke<ToolModuleDescriptor>('load_module', { id }),
  unloadModule: (id: string) => invoke<void>('unload_module', { id }),
  getDashboardSummary: () => invoke<DashboardSummary>('get_dashboard_summary'),
  getSettings: () => invoke<AppSettings>('get_settings'),
  saveSettings: (newSettings: AppSettings) =>
    invoke<AppSettings>('save_settings', { newSettings }),
  getDiagnostics: () => invoke<SystemDiagnostics>('get_diagnostics'),
  listJobs: (limit?: number) => invoke<JobRecord[]>('list_jobs', { limit }),
  cancelJob: (jobId: string) => invoke<boolean>('cancel_job', { jobId }),
  cleanTempDir: () => invoke<number>('clean_temp_dir'),
  revealInExplorer: (path: string) => invoke<void>('reveal_in_explorer', { path }),
  onJobUpdate: (cb: (job: JobRecord) => void): Promise<UnlistenFn> =>
    listen<JobRecord>('job://update', (event) => cb(event.payload)),

  // Phase 2: PDF commands
  pdfMerge: (inputs: string[], outputPath: string) =>
    invoke<PdfFileResult>('pdf_merge', { inputs, outputPath }),
  pdfSplit: (input: string, outputDir: string, mode: string, pageSpec: string) =>
    invoke<string[]>('pdf_split', { input, outputDir, mode, pageSpec }),
  pdfOrganize: (
    input: string,
    outputPath: string,
    pageOrder: number[] | null,
    rotations: Record<number, number>,
    cropMarginsPt: [number, number, number, number] | null
  ) =>
    invoke<PdfFileResult>('pdf_organize', {
      input,
      outputPath,
      pageOrder,
      rotations,
      cropMarginsPt,
    }),
  pdfCompress: (input: string, outputPath: string) =>
    invoke<CompressReport>('pdf_compress', { input, outputPath }),
  pdfStamp: (input: string, outputPath: string, options: StampOptions) =>
    invoke<PdfFileResult>('pdf_stamp', { input, outputPath, options }),
  pdfInspect: (input: string) => invoke<PdfInspection>('pdf_inspect', { input }),
  pdfUpdateMetadata: (
    input: string,
    outputPath: string,
    metadata: PdfMetadata,
    stripAll: boolean
  ) => invoke<PdfFileResult>('pdf_update_metadata', { input, outputPath, metadata, stripAll }),
  pdfExportText: (input: string, outputPath: string, format: string, pageSpec: string) =>
    invoke<PdfTextExportResult>('pdf_export_text', { input, outputPath, format, pageSpec }),
  pdfExtractImages: (input: string, outputDir: string) =>
    invoke<string[]>('pdf_extract_images', { input, outputDir }),
  pdfToImages: (
    input: string,
    outputDir: string,
    format: string,
    dpi: number,
    pageSpec: string
  ) => invoke<string[]>('pdf_to_images', { input, outputDir, format, dpi, pageSpec }),
  pdfPreviewPage: (input: string, pageNum: number, dpi?: number) =>
    invoke<PdfPreviewPage>('pdf_preview_page', { input, pageNum, dpi }),
  imagesToPdf: (
    inputs: string[],
    outputPath: string,
    pageMode: string,
    marginPt: number
  ) => invoke<PdfFileResult>('images_to_pdf', { inputs, outputPath, pageMode, marginPt }),

  // Phase 3: Image commands
  imageProcess: (input: string, outputPath: string, options: ImageTransformOptions) =>
    invoke<ImageOutputInfo>('image_process', { input, outputPath, options }),
  imageCollage: (
    inputs: string[],
    outputPath: string,
    columns: number,
    cellWidth: number,
    spacingPx: number,
    bgRgb: [number, number, number]
  ) =>
    invoke<ImageOutputInfo>('image_collage', {
      inputs,
      outputPath,
      options: { columns, cellWidth, spacingPx, bgRgb },
    }),
  imageRemoveBg: (input: string, outputPath: string, tolerance: number) =>
    invoke<ImageOutputInfo>('image_remove_bg', { input, outputPath, tolerance }),
  imageOcr: (input: string, lang: string) =>
    invoke<string>('image_ocr', { input, lang }),

  // Phase 4: Projects & Version History
  projectList: (search?: string) => invoke<ProjectSummary[]>('project_list', { search }),
  projectGet: (id: string) => invoke<ProjectDetail>('project_get', { id }),
  projectCreate: (name: string, kind: string, contentText: string, metadataJson?: string) =>
    invoke<ProjectDetail>('project_create', { name, kind, contentText, metadataJson }),
  projectSave: (
    id: string,
    name: string,
    contentText: string,
    createVersion: boolean,
    note?: string,
    metadataJson?: string
  ) =>
    invoke<ProjectDetail>('project_save', {
      id,
      name,
      contentText,
      metadataJson,
      createVersion,
      note,
    }),
  projectRename: (id: string, newName: string) =>
    invoke<ProjectDetail>('project_rename', { id, newName }),
  projectRestoreVersion: (projectId: string, versionId: number) =>
    invoke<ProjectDetail>('project_restore_version', { projectId, versionId }),
  projectDelete: (id: string) => invoke<boolean>('project_delete', { id }),
  projectAddAsset: (projectId: string, filePath: string) =>
    invoke<ProjectDetail>('project_add_asset', { projectId, filePath }),
  projectRemoveAsset: (projectId: string, filename: string) =>
    invoke<ProjectDetail>('project_remove_asset', { projectId, filename }),
  projectExportAsset: (projectId: string, filename: string, outputPath: string) =>
    invoke<string>('project_export_asset', { projectId, filename, outputPath }),

  // Phase 5: Audio & Video
  mediaProbe: (input: string) => invoke<MediaInfo>('media_probe', { input }),
  audioProcess: (inputs: string[], outputPath: string, options: AudioOptions) =>
    invoke<string>('audio_process', { inputs, outputPath, options }),
  videoProcess: (input: string, outputPath: string, options: VideoOptions) =>
    invoke<string[]>('video_process', { input, outputPath, options }),

  // Phase 6: Office
  officeGetStatus: () => invoke<OfficeEnginesStatus>('office_get_status'),
  officeConvert: (
    input: string,
    outputPath: string,
    conversion: string,
    engine: string
  ) => invoke<OfficeConversionResult>('office_convert', { input, outputPath, conversion, engine }),

  // Phase 7: LaTeX Studio
  latexStatus: () => invoke<LatexEngineStatus>('latex_status'),
  latexTemplates: () => invoke<LatexTemplate[]>('latex_templates'),
  latexCompile: (
    source: string,
    outputPdfPath: string,
    engine: string,
    projectId: string | null
  ) =>
    invoke<LatexCompileResult>('latex_compile', {
      source,
      outputPdfPath,
      engine,
      projectId,
    }),
};
