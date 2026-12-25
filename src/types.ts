export type Language = 'zhCn' | 'en';
export type ThemeMode = 'system' | 'light' | 'dark';
export type UiFontScale = 'small' | 'normal' | 'large' | 'xlarge' | 'xxlarge';
export type WorkMode = 'split' | 'reading' | 'source';
export type RefreshMode = 'debounce' | 'realtime' | 'manual';
export type PdfEngine = 'webView' | 'typst';
export type WordMode = 'basic' | 'omml';
export type TypstFormat = 'pdf' | 'svg' | 'png';
export type TypstExportFormat = TypstFormat | 'htmlExperimental';
export type UpdateChannel = 'stable' | 'beta';
export type AppView = 'home' | 'editor' | 'convert' | 'settings';

export interface AppConfig {
  language: Language;
  theme: ThemeMode;
  uiFontScale: UiFontScale;
  defaultWorkMode: WorkMode;
  showTocOnStartup: boolean;
  editorSyntaxHighlight: boolean;
  previewRefreshMode: RefreshMode;
  previewDebounceMs: number;
  editorFontSize: number;
  previewZoom: number;
  editorSplitRatio: number;
  defaultExportDir: string | null;
  largeDocThresholdKb: number;
  defaultPdfEngine: PdfEngine;
  defaultWordMode: WordMode;
  defaultTypstFormat: TypstFormat;
  pluginUpdateChannel: UpdateChannel;
  pluginMirror: string | null;
  autoCheckPluginUpdates: boolean;
  assocSelected: string[];
  assocCustom: string[];
}

export interface AssocExtState {
  ext: string;
  associated: boolean;
}

export interface AssocGroupState {
  name: string;
  extensions: AssocExtState[];
}

export interface AssocState {
  groups: AssocGroupState[];
  selected: string[];
  custom: string[];
  platformSupported: boolean;
}

export interface RecentFile {
  path: string;
  name: string;
  openedAt: number;
  size: number;
}

export interface DirEntry {
  name: string;
  path: string;
  isDir: boolean;
  size: number;
  ext: string;
}

export interface TextFile {
  content: string;
  encoding: string;
  eol: 'LF' | 'CRLF' | string;
  hasBom: boolean;
}

export interface BlockAnchor {
  startLine: number;
  endLine: number;
  htmlId: string;
}

export interface TocItem {
  level: number;
  text: string;
  sourceLine: number;
  anchorId: string;
}

export interface FrontmatterEntry {
  key: string;
  value: string;
}

export interface ParsedDoc {
  html: string;
  anchors: BlockAnchor[];
  toc: TocItem[];
  frontmatter: FrontmatterEntry[];
  wordCount: number;
}

export interface PluginFormat {
  format: string;
  experimental: boolean;
}

export interface PluginManifest {
  id: string;
  name: string;
  description: string;
  category: string;
  version: string;
  apiVersion: number;
  platforms: string[];
  downloadUrl: string;
  sizeBytes: number;
  installedSizeBytes: number;
  sha256: string;
  signature: string | null;
  license: string;
  sourceUrl: string | null;
  formats?: PluginFormat[] | null;
  requires?: string[] | null;
  publishedAt?: string | null;
  changelog?: string | null;
  source?: string | null;
  assetPlatformAware?: boolean;
}

export interface TypstExportResult {
  output: string;
  format: string;
  experimental: boolean;
  isArchive: boolean;
  warning: string | null;
}

export type PluginStatus =
  | { kind: 'notInstalled' }
  | { kind: 'downloading'; progress: number }
  | { kind: 'verifying' }
  | { kind: 'installed'; version: string; path: string }
  | { kind: 'updateAvailable'; installed: string; latest: string }
  | { kind: 'failed'; message: string }
  | { kind: 'incompatible'; reason: string };

export interface PluginCard {
  manifest: PluginManifest;
  status: PluginStatus;
  compatible: boolean;
  history: PluginManifest[];
  sourceKind: 'official' | 'community';
}

export type ConvertStatus = 'pending' | 'running' | 'success' | 'failed' | 'cancelled';

export interface ConvertJob {
  id: string;
  input: string;
  output: string | null;
  status: ConvertStatus;
  error: string | null;
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  available: boolean;
  downloadUrl: string | null;
  message: string;
}

export interface DocumentTab {
  id: string;
  path: string | null;
  title: string;
  content: string;
  encoding: string;
  eol: string;
  hasBom: boolean;
  dirty: boolean;
  mode: WorkMode;
  scrollTop: number;
  cursorLine: number;
  anchors: BlockAnchor[];
  toc: TocItem[];
  frontmatter: FrontmatterEntry[];
  readOnly: boolean;
  fileType: 'markdown' | 'text' | 'pdf' | 'folder' | 'image';
  /** 由预览插件产出的 HTML（以沙箱 iframe 展示），打开即预览模式 */
  previewHtml?: boolean;
  viewScroll: number;
}
