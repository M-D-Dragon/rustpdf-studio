import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export type ModuleCategory =
  | 'pdf'
  | 'video'
  | 'audio'
  | 'image'
  | 'office'
  | 'latex'
  | 'batch'
  | 'archive'
  | 'projects';

export interface GpuMediaCapabilities {
  detectedGpus: string[];
  h264Encoder: string | null;
  hevcEncoder: string | null;
  av1Encoder: string | null;
  availableEncoders: string[];
  availableCpuEncoders: string[];
  hwaccelDecode: string | null;
}

export interface AppInstallInfo {
  installKind: 'msi' | 'nsis' | 'portable' | string;
  installedVersion: string | null;
  productCode: string | null;
  installLocation: string | null;
  canUninstall: boolean;
}

export interface CpuDetails {
  brand: string;
  vendor: string;
  physicalCores: number;
  logicalThreads: number;
  frequencyMhz: number;
  maxClockMhz: number | null;
  l2CacheKb: number | null;
  l3CacheMb: number | null;
  usagePercent: number;
  perCoreUsage: number[];
  arch: string;
  socketOrCaption: string | null;
}

export interface GpuDeviceInfo {
  name: string;
  vendor: string;
  vramGb: number | null;
  vramUsedMb: number | null;
  gpuLoadPercent: number | null;
  driverVersion: string | null;
  driverDate: string | null;
  processor: string | null;
  resolution: string | null;
  refreshRateHz: number | null;
  temperatureC: number | null;
}

export interface MotherboardInfo {
  manufacturer: string;
  product: string;
  version: string;
  systemModel: string;
  biosVersion: string;
  biosDate: string;
  bootMode: string;
  secureBoot: boolean | null;
  tpmPresent: boolean | null;
}

export interface MemoryModuleInfo {
  slot: string;
  manufacturer: string;
  capacityGb: number;
  speedMhz: number | null;
  memoryType: string;
  formFactor: string | null;
  partNumber: string | null;
}

export interface NetworkInterfaceInfo {
  name: string;
  ipAddresses: string[];
  macAddress: string;
  rxTotalMb: number;
  txTotalMb: number;
}

export interface CompatibilityCheck {
  id: string;
  label: string;
  ok: boolean;
  detail: string;
}

export interface CompatibilityReport {
  compatible: boolean;
  tierLabel: string;
  webview2Version: string | null;
  pc2016Verdict: string;
  checks: CompatibilityCheck[];
}

export interface StorageVolumeInfo {
  name: string;
  mountPoint: string;
  fileSystem: string;
  kind: string;
  totalGb: number;
  availableGb: number;
  usedGb: number;
  usedPercent: number;
  lowSpaceWarning: boolean;
}

export interface SystemHardwareInfo {
  osName: string;
  osVersion: string;
  osBuild: string;
  kernelVersion: string;
  hostname: string;
  currentUser: string;
  uptimeSec: number;
  processCount: number;
  powerSource: string;
  batteryPercent: number | null;
  cpu: CpuDetails;
  totalRamGb: number;
  usedRamGb: number;
  availableRamGb: number;
  ramUsedPercent: number;
  totalSwapGb: number;
  usedSwapGb: number;
  swapUsedPercent: number;
  memoryModules: MemoryModuleInfo[];
  motherboard: MotherboardInfo;
  gpus: GpuDeviceInfo[];
  mediaEncoders: GpuMediaCapabilities;
  storage: StorageVolumeInfo[];
  networks: NetworkInterfaceInfo[];
  compatibility: CompatibilityReport;
  appInstall: AppInstallInfo;
  appVersion: string;
}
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
  ghostscriptPath?: string | null;
  updateChannel?: 'stable' | 'nightly' | string;
  updateRepo?: string;
  autoCheckUpdates?: boolean;
}

export interface EngineProbe {
  id: string;
  name: string;
  available: boolean;
  path: string | null;
  version: string | null;
  updateAvailable: string | null;
  installMethod: string;
  isOptional: boolean;
  requiredFor: string;
  installHint: string;
}

export interface EngineDetectItem {
  id: string;
  name: string;
  found: boolean;
  path: string | null;
  version: string | null;
  source: string;
}

export interface EngineAutoDetectReport {
  settings: AppSettings;
  items: EngineDetectItem[];
  foundCount: number;
  missingCount: number;
}

export interface EngineInstallResult {
  engineId: string;
  action: string;
  success: boolean;
  methodUsed: string;
  message: string;
  detectedPath: string | null;
}

export interface AppUpdateInfo {
  currentVersion: string;
  channel: string;
  repo: string;
  updateAvailable: boolean;
  latestTag: string | null;
  latestName: string | null;
  isPrerelease: boolean;
  isHotfix?: boolean;
  publishedAt: string | null;
  releaseNotes: string | null;
  releaseUrl: string | null;
  assetName: string | null;
  assetUrl: string | null;
  assetSizeBytes: number;
  assetSha256?: string | null;
  altAssetName: string | null;
  altAssetUrl: string | null;
  altAssetSizeBytes: number;
  altAssetSha256?: string | null;
  installInfo: AppInstallInfo;
  statusMessage: string;
}

export interface PdfComparePageDiff {
  pageNum: number;
  visualSimilarityPct: number;
  textChanged: boolean;
  leftChars: number;
  rightChars: number;
  note: string;
}

export interface PdfCompareReport {
  leftPages: number;
  rightPages: number;
  identicalPages: number;
  changedPages: number;
  overallSimilarityPct: number;
  summary: string;
  pages: PdfComparePageDiff[];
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
  optimizedImages?: number;
  dedupedObjects?: number;
  monochromeConverted?: number;
  engineUsed?: string;
}

export interface PdfSpaceCategory {
  id: string;
  label: string;
  bytes: number;
  percent: number;
}

export interface PdfSpaceAuditReport {
  totalBytes: number;
  pageCount: number;
  categories: PdfSpaceCategory[];
}

export interface FauxRedactionFinding {
  page: number;
  kind: string;
  label: string;
  detail: string;
}

export interface FauxRedactionReport {
  pagesChecked: number;
  totalFindings: number;
  isClean: boolean;
  summary: string;
  findings: FauxRedactionFinding[];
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

export interface PdfEstimate {
  inputBytes: number;
  totalPages: number;
  estimatedMinBytes: number;
  estimatedMaxBytes: number;
  summary: string;
}

export interface RedactReport {
  outputPath: string;
  outputBytes: number;
  termsRedacted: number;
  hiddenItemsRemoved: number;
}

export interface SignOptions {
  signerName: string;
  reason?: string | null;
  location?: string | null;
  pageScope: string;
  position: string;
  signaturePngBase64: string;
}

export interface ImageEstimate {
  inputBytes: number;
  sourceWidth: number;
  sourceHeight: number;
  targetWidth: number;
  targetHeight: number;
  estimatedMinBytes: number;
  estimatedMaxBytes: number;
}

export interface OfficeEstimate {
  inputBytes: number;
  detail: string;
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

export interface ImageThumbnailInfo {
  path: string;
  width: number;
  height: number;
  dataUrl: string;
}

export interface ImagePageConfig {
  rotateDeg?: number | null;
  label?: string | null;
}

export interface ImageComparePreview {
  beforeBytes: number;
  afterBytes: number;
  savedBytes: number;
  width: number;
  height: number;
  beforeDataUrl: string;
  afterDataUrl: string;
}

export interface ZipExtractOptions {
  lowSsdMode: boolean;
  deleteZipAfter: boolean;
  createSubfolder: boolean;
}

export interface ZipEntryPreview {
  name: string;
  compressedBytes: number;
  uncompressedBytes: number;
  isDir: boolean;
}

export interface ZipArchiveSummary {
  fileName: string;
  zipBytes: number;
  entryCount: number;
  fileCount: number;
  uncompressedBytes: number;
  estimatedPeakStandardBytes: number;
  estimatedPeakLowSsdBytes: number;
  ssdSavedBytes: number;
  availableDiskBytes: number;
  fitsStandard: boolean;
  fitsLowSsd: boolean;
  topEntries: ZipEntryPreview[];
}

export interface ZipExtractReport {
  outputDir: string;
  filesExtracted: number;
  zipBytesInitial: number;
  uncompressedBytes: number;
  standardPeakBytes: number;
  observedPeakBytes: number;
  peakSsdSavedBytes: number;
  zipDeleted: boolean;
  lowSsdUsed: boolean;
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
  fileSize: number;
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
  speedFactor?: number | null;
  reverse?: boolean | null;
  normalize?: boolean | null;
  fadeInSec?: number | null;
  fadeOutSec?: number | null;
  noiseReduce?: boolean | null;
  voiceClarity?: boolean | null;
  bassBoost?: boolean | null;
  trimSilence?: boolean | null;
  channels?: number | null;
}

export interface VideoOptions {
  operation: string;
  outputFormat: string;
  crf?: number | null;
  codec?: string | null;
  hwMode?: string | null;
  speedPreset?: string | null;
  fastTrim?: boolean | null;
  startSec?: number | null;
  durationSec?: number | null;
  targetHeight?: number | null;
  fps?: number | null;
  skipIfLarger?: boolean | null;
  compressionLevel?: string | null;
  targetSizeMb?: number | null;
  cropAspect?: string | null;
  rotateDeg?: number | null;
  flipH?: boolean | null;
  flipV?: boolean | null;
  playbackSpeed?: number | null;
}

export interface VideoCompressSampleResult {
  sampleDurationSec: number;
  sampleSourceBytes: number;
  sampleOutputBytes: number;
  deltaPercent: number;
  estimatedFinalBytes: number;
  sourceTotalBytes: number;
  estimatedSavedBytes: number;
  targetWidth: number | null;
  targetHeight: number | null;
  encoderUsed: string;
  warningMessage: string | null;
  beforeFrameDataUrl: string | null;
  afterFrameDataUrl: string | null;
}

export interface VideoBatchTask {
  input: string;
  replaceOriginal: boolean;
  options: VideoOptions;
}

export interface VideoBatchItemResult {
  inputPath: string;
  outputPaths: string[];
  inputBytes: number;
  outputBytes: number;
  success: boolean;
  error: string | null;
}

export interface VideoBatchReport {
  totalVideos: number;
  succeeded: number;
  failed: number;
  totalInputBytes: number;
  totalOutputBytes: number;
  items: VideoBatchItemResult[];
}

export interface BatchOptions {
  format?: string | null;
  quality?: number | null;
  maxWidth?: number | null;
  crf?: number | null;
  codec?: string | null;
  hwMode?: string | null;
  speedPreset?: string | null;
  targetHeight?: number | null;
  bitrateKbps?: number | null;
  rotateDeg?: number | null;
  filter?: string | null;
  tolerance?: number | null;
  watermarkText?: string | null;
  pageNumbers?: boolean | null;
  password?: string | null;
  normalize?: boolean | null;
}

export interface BatchItemResult {
  inputPath: string;
  outputPath: string | null;
  inputBytes: number;
  outputBytes: number;
  success: boolean;
  error: string | null;
}

export interface BatchReport {
  totalFiles: number;
  succeeded: number;
  failed: number;
  totalInputBytes: number;
  totalOutputBytes: number;
  items: BatchItemResult[];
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

export interface LatexPackageInfo {
  name: string;
  category: string;
  description: string;
  snippet: string;
  example: string;
  sizeMb: number;
  installed: boolean;
  engineNote: string;
}

export interface LatexLibraryReport {
  compilerName: string | null;
  packageManager?: string | null;
  kpsewhichAvailable: boolean;
  localCacheMb: number;
  totalCatalogSizeMb: number;
  installedCount: number;
  totalCount: number;
  packages: LatexPackageInfo[];
}

export interface LatexProjectImageItem {
  filename: string;
  bytes: number;
  width: number;
  height: number;
  dataUrl: string;
  includePath: string;
  snippet: string;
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
  getDiagnosticsWithUpdates: () => invoke<SystemDiagnostics>('get_diagnostics_with_updates'),
  autoDetectEngines: (applyToSettings = true) =>
    invoke<EngineAutoDetectReport>('auto_detect_engines', { applyToSettings }),
  installExternalEngine: (engineId: string, upgrade = false) =>
    invoke<EngineInstallResult>('install_external_engine', { engineId, upgrade }),
  checkAppUpdate: (channelOverride?: string | null, repoOverride?: string | null) =>
    invoke<AppUpdateInfo>('check_app_update', { channelOverride, repoOverride }),
  installAppUpdate: (assetUrl: string, assetName: string, expectedSha256?: string | null) =>
    invoke<string>('install_app_update', { assetUrl, assetName, expectedSha256 }),
  getAppInstallInfo: () => invoke<AppInstallInfo>('get_app_install_info'),
  uninstallApp: () => invoke<string>('uninstall_app'),
  getHardwareInfo: () => invoke<SystemHardwareInfo>('get_hardware_info'),
  listJobs: (limit?: number) => invoke<JobRecord[]>('list_jobs', { limit }),
  deleteHistoryJobs: (ids: string[]) => invoke<number>('delete_history_jobs', { ids }),
  clearHistoryJobs: (scope: 'all' | 'finished' | 'failed') =>
    invoke<number>('clear_history_jobs', { scope }),
  deleteRecentFile: (id: number) => invoke<boolean>('delete_recent_file', { id }),
  clearRecentFiles: () => invoke<number>('clear_recent_files'),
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
    outputPath: string | null,
    pageOrder: number[] | null,
    rotations: Record<number, number>,
    cropMarginsPt: [number, number, number, number] | null,
    replaceOriginal = false
  ) =>
    invoke<PdfFileResult>('pdf_organize', {
      input,
      outputPath,
      replaceOriginal,
      pageOrder,
      rotations,
      cropMarginsPt,
    }),
  pdfCompress: (
    input: string,
    outputPath: string | null,
    replaceOriginal = false,
    level: 'low' | 'recommended' | 'extreme' | 'light' | 'balanced' | 'strong' | 'ultra' = 'recommended',
    engine: 'auto' | 'native' | 'ghostscript' = 'auto'
  ) => invoke<CompressReport>('pdf_compress', { input, outputPath, replaceOriginal, level, engine }),
  pdfAuditSpace: (input: string) => invoke<PdfSpaceAuditReport>('pdf_audit_space', { input }),
  pdfAuditRedactions: (input: string) =>
    invoke<FauxRedactionReport>('pdf_audit_redactions', { input }),
  pdfStamp: (
    input: string,
    outputPath: string | null,
    options: StampOptions,
    replaceOriginal = false
  ) => invoke<PdfFileResult>('pdf_stamp', { input, outputPath, replaceOriginal, options }),
  pdfInspect: (input: string) => invoke<PdfInspection>('pdf_inspect', { input }),
  pdfUpdateMetadata: (
    input: string,
    outputPath: string | null,
    metadata: PdfMetadata,
    stripAll: boolean,
    replaceOriginal = false
  ) =>
    invoke<PdfFileResult>('pdf_update_metadata', {
      input,
      outputPath,
      replaceOriginal,
      metadata,
      stripAll,
    }),
  pdfEstimate: (inputs: string[], toolId: string, dpi?: number, format?: string) =>
    invoke<PdfEstimate>('pdf_estimate', { inputs, toolId, dpi, format }),
  pdfCompare: (leftInput: string, rightInput: string) =>
    invoke<PdfCompareReport>('pdf_compare', { leftInput, rightInput }),
  pdfProtect: (
    input: string,
    outputPath: string | null,
    userPassword: string,
    ownerPassword: string,
    replaceOriginal = false,
    allowPrint = true,
    allowCopy = true
  ) =>
    invoke<PdfFileResult>('pdf_protect', {
      input,
      outputPath,
      replaceOriginal,
      userPassword,
      ownerPassword,
      allowPrint,
      allowCopy,
    }),
  pdfUnlock: (
    input: string,
    outputPath: string | null,
    password: string,
    replaceOriginal = false
  ) =>
    invoke<PdfFileResult>('pdf_unlock', {
      input,
      outputPath,
      replaceOriginal,
      password,
    }),
  pdfRedact: (
    input: string,
    outputPath: string | null,
    terms: string[],
    replacementLabel: string,
    scrubHidden: boolean,
    replaceOriginal = false
  ) =>
    invoke<RedactReport>('pdf_redact', {
      input,
      outputPath,
      replaceOriginal,
      terms,
      replacementLabel,
      scrubHidden,
    }),
  pdfSign: (
    input: string,
    outputPath: string | null,
    options: SignOptions,
    replaceOriginal = false
  ) =>
    invoke<PdfFileResult>('pdf_sign', {
      input,
      outputPath,
      replaceOriginal,
      options,
    }),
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
    outputPath: string | null,
    pageMode: string,
    marginPt: number,
    replaceOriginal = false,
    itemConfigs?: ImagePageConfig[]
  ) =>
    invoke<PdfFileResult>('images_to_pdf', {
      inputs,
      outputPath,
      replaceOriginal,
      pageMode,
      marginPt,
      itemConfigs,
    }),

  // Phase 3: Image commands
  imageEstimate: (
    input: string,
    format: string,
    quality: number,
    resizeWidth: number | null,
    resizeHeight: number | null,
    keepAspect: boolean,
    rotateDeg: number
  ) =>
    invoke<ImageEstimate>('image_estimate', {
      input,
      format,
      quality,
      resizeWidth,
      resizeHeight,
      keepAspect,
      rotateDeg,
    }),
  imagePreviewCompare: (input: string, options: ImageTransformOptions) =>
    invoke<ImageComparePreview>('image_preview_compare', { input, options }),
  imageThumbnails: (inputs: string[], maxPx = 240) =>
    invoke<ImageThumbnailInfo[]>('image_thumbnails', { inputs, maxPx }),
  imageProcess: (
    input: string,
    outputPath: string | null,
    options: ImageTransformOptions,
    replaceOriginal = false
  ) => invoke<ImageOutputInfo>('image_process', { input, outputPath, replaceOriginal, options }),
  imageCollage: (
    inputs: string[],
    outputPath: string,
    columns: number,
    cellWidth: number,
    spacingPx: number,
    bgRgb: [number, number, number],
    layout?: 'grid' | 'vertical' | 'horizontal',
    rotations?: number[]
  ) =>
    invoke<ImageOutputInfo>('image_collage', {
      inputs,
      outputPath,
      options: { columns, cellWidth, spacingPx, bgRgb, layout, rotations },
    }),
  imageRemoveBg: (
    input: string,
    outputPath: string | null,
    tolerance: number,
    replaceOriginal = false
  ) => invoke<ImageOutputInfo>('image_remove_bg', { input, outputPath, replaceOriginal, tolerance }),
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
  mediaGpuInfo: () => invoke<GpuMediaCapabilities>('media_gpu_info'),
  mediaProbe: (input: string) => invoke<MediaInfo>('media_probe', { input }),
  videoPreviewCompress: (input: string, options: VideoOptions) =>
    invoke<VideoCompressSampleResult>('video_preview_compress', { input, options }),
  audioProcess: (
    inputs: string[],
    outputPath: string | null,
    options: AudioOptions,
    replaceOriginal = false,
    toolId?: string
  ) => invoke<string>('audio_process', { inputs, outputPath, replaceOriginal, toolId, options }),
  videoProcess: (
    input: string,
    outputPath: string | null,
    options: VideoOptions,
    replaceOriginal = false,
    toolId?: string
  ) => invoke<string[]>('video_process', { input, outputPath, replaceOriginal, toolId, options }),
  videoProcessBatch: (
    tasks: VideoBatchTask[],
    outputDir: string | null,
    parallelism = 2,
    toolId?: string
  ) => invoke<VideoBatchReport>('video_process_batch', { tasks, outputDir, parallelism, toolId }),
  videoMerge: (inputs: string[], outputPath: string, options: VideoOptions, toolId?: string) =>
    invoke<string>('video_merge', { inputs, outputPath, toolId, options }),

  // Archive / Low-SSD ZIP extraction
  zipInspect: (input: string) => invoke<ZipArchiveSummary>('zip_inspect', { input }),
  zipExtract: (input: string, outputDir: string, options: ZipExtractOptions) =>
    invoke<ZipExtractReport>('zip_extract', { input, outputDir, options }),

  // Phase 6: Office
  officeGetStatus: () => invoke<OfficeEnginesStatus>('office_get_status'),
  officeEstimate: (input: string, conversion: string) =>
    invoke<OfficeEstimate>('office_estimate', { input, conversion }),
  officeConvert: (
    input: string,
    outputPath: string | null,
    conversion: string,
    engine: string,
    replaceOriginal = false
  ) =>
    invoke<OfficeConversionResult>('office_convert', {
      input,
      outputPath,
      replaceOriginal,
      conversion,
      engine,
    }),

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
  latexPackageLibrary: () => invoke<LatexLibraryReport>('latex_package_library'),
  latexInstallPackage: (name: string) => invoke<string>('latex_install_package', { name }),
  latexUninstallPackage: (name: string) => invoke<string>('latex_uninstall_package', { name }),
  latexProjectImages: (projectId: string) =>
    invoke<LatexProjectImageItem[]>('latex_project_images', { projectId }),
  latexExportFolder: (projectId: string, targetDir: string, source: string) =>
    invoke<string>('latex_export_folder', { projectId, targetDir, source }),

  // Phase 8: Batch Queue
  batchRun: (
    mode: string,
    inputs: string[],
    outputDir: string | null,
    replaceOriginal: boolean,
    options: BatchOptions
  ) =>
    invoke<BatchReport>('batch_run', {
      mode,
      inputs,
      outputDir,
      replaceOriginal,
      options,
    }),
};
