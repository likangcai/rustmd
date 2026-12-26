import { invoke } from '@tauri-apps/api/core';
import { listen, emit, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AppConfig,
  ConvertJob,
  DirEntry,
  ParsedDoc,
  PluginCard,
  RecentFile,
  TextFile,
  TypstExportResult,
  UpdateInfo,
} from './types';

export const isTauri = () => '__TAURI_INTERNALS__' in window;

export const api = {
  readTextFile: (path: string) => invoke<TextFile>('read_text_file', { path }),
  writeTextFile: (path: string, content: string, encoding: string, eol: string, hasBom: boolean) =>
    invoke<void>('write_text_file', { path, content, encoding, eol, hasBom }),
  parseMarkdown: (source: string) => invoke<ParsedDoc>('parse_markdown', { source }),
  listDir: (path: string) => invoke<DirEntry[]>('list_dir', { path }),
  getRecentFiles: () => invoke<RecentFile[]>('get_recent_files'),
  addRecent: (path: string, name: string, size: number) =>
    invoke<RecentFile[]>('add_recent', { path, name, size }),
  removeRecent: (path: string) => invoke<RecentFile[]>('remove_recent', { path }),
  clearRecent: () => invoke<RecentFile[]>('clear_recent'),
  getConfig: () => invoke<AppConfig>('get_config'),
  updateConfig: (patch: Partial<AppConfig>) => invoke<AppConfig>('update_config', { patch }),
  registerFileAssoc: () => invoke<string>('register_file_assoc'),
  queryFileAssoc: () => invoke<import('./types').AssocState>('query_file_assoc'),
  applyFileAssoc: (selected: string[], custom: string[]) =>
    invoke<string>('apply_file_assoc', { selected, custom }),
  exportHtml: (
    title: string,
    html: string,
    extraCss: string | undefined,
    outputPath: string,
    baseDir: string | undefined,
  ) => invoke<string>('export_html', { title, html, extraCss, outputPath, baseDir }),
  exportPdfWebView: (title: string, html: string, extraCss?: string) =>
    invoke<string>('export_pdf_webview', { title, html, extraCss }),
  appendDiagLog: (line: string) => invoke<void>('append_diag_log', { line }),
  exportPdfHeadless: (title: string, html: string, extraCss: string | undefined, outputPath: string) =>
    invoke<string>('export_pdf_headless', { title, html, extraCss, outputPath }),
  exportDocxLight: (
    title: string,
    html: string,
    frontmatter: unknown[] | undefined,
    outputPath: string,
    baseDir: string | undefined,
  ) => invoke<string>('export_docx_light', { title, html, frontmatter, outputPath, baseDir }),
  exportTypst: (
    input: string,
    outputDir: string,
    format: string,
    allowExperimental?: boolean,
  ) => invoke<TypstExportResult>('export_typst', { input, outputDir, format, allowExperimental }),
  openOutputDir: (path: string) => invoke<void>('open_output_dir', { path }),
  listPlugins: () => invoke<PluginCard[]>('list_plugins'),
  listPluginSources: () => invoke<string[]>('list_plugin_sources'),
  addPluginSource: (url: string) => invoke<void>('add_plugin_source', { url }),
  removePluginSource: (url: string) => invoke<void>('remove_plugin_source', { url }),
  previewPluginSource: (url: string) =>
    invoke<{ sourceId: string; name: string; homepage: string | null; plugins: { id: string; name: string; version: string }[] }>('preview_plugin_source', { url }),
  pluginOfflineUrls: (id: string) => invoke<string[]>('plugin_offline_urls', { id }),
  installPlugin: (id: string) => invoke<string>('install_plugin', { id }),
  uninstallPlugin: (id: string) => invoke<string>('uninstall_plugin', { id }),
  updatePlugin: (id: string) => invoke<string>('update_plugin', { id }),
  importPluginPackage: (packagePath: string, expectedSha256?: string) =>
    invoke<string>('import_plugin_package', { packagePath, expectedSha256 }),
  checkPluginUpdates: () => invoke<[string, string][]>('check_plugin_updates'),
  convertToMd: (inputs: string[], outputDir?: string) =>
    invoke<ConvertJob[]>('convert_to_md', { inputs, outputDir }),
  getConvertJobs: () => invoke<ConvertJob[]>('get_convert_jobs'),
  cancelConvert: (id: string) => invoke<boolean>('cancel_convert', { id }),
  retryConvert: (id: string) => invoke<ConvertJob | null>('retry_convert', { id }),
  checkUpdate: () => invoke<UpdateInfo>('check_update'),
  openExternal: (url: string) => invoke<void>('open_external', { url }),
  watchFile: (path: string) => invoke<void>('watch_file', { path }),
  unwatchFile: () => invoke<void>('unwatch_file'),
  readFileBase64: (path: string, mime?: string) =>
    invoke<string>('read_file_base64', { path, mime }),
  pathExists: (path: string) => invoke<boolean>('path_exists', { path }),
  pathInfo: (path: string) =>
    invoke<{ exists: boolean; isDir: boolean; size: number }>('path_info', { path }),
  getInitialPath: () => invoke<string | null>('get_initial_path'),
  getPreviewRoute: (ext: string) =>
    invoke<{ pluginId: string; pluginName: string; version: string; installed: boolean } | null>('get_preview_route', { ext }),
  previewFileWithPlugin: (path: string) =>
    invoke<{ pluginId: string; pluginName: string; html: string }>('preview_file_with_plugin', { path }),
};

export function listenEvent<T>(name: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(name, (event) => handler(event.payload));
}

export function emitEvent(name: string, payload?: unknown) {
  if (isTauri()) emit(name, payload).catch(() => {});
}
