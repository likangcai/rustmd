import DOMPurify from 'dompurify';
import { api } from './api';
import type { AppHost } from './host';
import { t } from './i18n';
import { h, pickSavePath, showDialog, toast } from './ui';

export interface ExportSource {
  path: string;
  title: string;
  html: string;
  frontmatter: unknown[];
  baseDir: string | undefined;
}

interface FormatChoice {
  value: string;
  label: string;
  note: string;
  requires?: string;
  experimental?: boolean;
}

function formatChoices(): FormatChoice[] {
  return [
    { value: 'html', label: t('selfContainedHtml'), note: '预览 DOM + 内联资源 · 主包内置' },
    { value: 'docx', label: t('basicWord'), note: '轻量 OOXML · 主包内置' },
    { value: 'pdf', label: t('printPdf'), note: '无头渲染直接产出文件 · 强制浅色' },
    { value: 'typst-pdf', label: t('typstPdf'), note: 'typst_export · 稳定', requires: 'typst_export' },
    { value: 'typst-svg', label: t('typstSvg'), note: 'typst_export · 多页 ZIP', requires: 'typst_export' },
    { value: 'typst-png', label: t('typstPng'), note: 'typst_export · 多页 ZIP', requires: 'typst_export' },
    {
      value: 'typst-html',
      label: t('typstHtmlAdvanced'),
      note: '实验性语义输出 · 不替代主包自包含 HTML',
      requires: 'typst_export',
      experimental: true,
    },
  ];
}

/** 场景内首次触发插件功能：安装并继续 / 仅打开插件管理 / 取消。返回是否应继续原操作。 */
export async function ensurePlugin(
  host: AppHost,
  feature: string,
  pluginId: string,
): Promise<boolean> {
  const choice = await showDialog(
    t('pluginRequiredTitle'),
    t('pluginRequiredHint', { feature, plugin: pluginId }),
    [
      { label: t('installAndContinue'), value: 'install', primary: true },
      { label: t('onlyOpenPluginManager'), value: 'manager' },
      { label: t('cancel'), value: 'cancel' },
    ],
  );
  if (choice === 'cancel') return false;
  if (choice === 'manager') {
    host.showSettings('plugins');
    return false;
  }
  try {
    toast(`正在安装 ${pluginId}…`, 'info');
    await api.installPlugin(pluginId);
    toast(`${pluginId} 安装成功`, 'success');
    return true;
  } catch (e) {
    toast(`安装失败：${String(e)}，可在插件管理页导入离线包`, 'error');
    host.showSettings('plugins');
    return false;
  }
}

/** 打开输出文件或其所在目录。 */
export async function openOutputDir(path: string) {
  try {
    await api.openOutputDir(path);
  } catch {
    const sep = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
    const dir = sep >= 0 ? path.slice(0, sep) : path;
    await api.openExternal(`file:///${dir.replace(/\\/g, '/')}`).catch(() => toast(dir, 'info'));
  }
}

function sourceDir(source: ExportSource, host: AppHost): string {
  if (host.config.defaultExportDir) return host.config.defaultExportDir;
  const sep = Math.max(source.path.lastIndexOf('/'), source.path.lastIndexOf('\\'));
  return sep >= 0 ? source.path.slice(0, sep) : '.';
}

function printHtml(title: string, html: string) {
  const iframe = document.createElement('iframe');
  iframe.style.display = 'none';
  // 打印 iframe 与主窗口同源，srcdoc 必须二次清洗（防 Sankey 标签回写等绕过路径）
  iframe.srcdoc = DOMPurify.sanitize(html, { WHOLE_DOCUMENT: true, ADD_TAGS: ['style'] });
  document.body.append(iframe);
  iframe.onload = () => {
    iframe.contentWindow?.focus();
    iframe.contentWindow?.print();
    setTimeout(() => iframe.remove(), 5000);
  };
}

export async function runTypstExport(
  host: AppHost,
  source: ExportSource,
  format: string,
  allowExperimental = false,
): Promise<void> {
  const doExport = async (confirmed: boolean) => {
    try {
      const result = await api.exportTypst(
        source.path,
        sourceDir(source, host),
        format,
        confirmed,
      );
      const msg = result.warning ? `${result.output}（${result.warning}）` : result.output;
      toast(`Typst 导出成功：${msg}`, 'success');
    } catch (e) {
      const err = String(e);
      if (err.startsWith('PLUGIN_REQUIRED:typst_export')) {
        if (await ensurePlugin(host, `Typst ${format.toUpperCase()} 导出`, 'typst_export')) {
          await doExport(confirmed);
        }
        return;
      }
      if (err.startsWith('EXPERIMENTAL_CONFIRM')) {
        const choice = await showDialog(t('experimental'), t('experimentalHtmlWarning'), [
          { label: '继续导出', value: 'yes', danger: true },
          { label: t('cancel'), value: 'cancel' },
        ]);
        if (choice === 'yes') await doExport(true);
        return;
      }
      toast(`Typst 导出失败：${err}`, 'error');
    }
  };
  await doExport(allowExperimental);
}

/** 选择导出格式（高级实验性选项单独分组并标注）。 */
export function pickExportFormat(): Promise<string | null> {
  return new Promise((resolve) => {
    const backdrop = h('div', { class: 'dialog-backdrop' });
    const close = (value: string | null) => {
      backdrop.remove();
      resolve(value);
    };
    const list = h('div', { style: 'display:flex;flex-direction:column;gap:6px;margin:12px 0 4px' });
    for (const c of formatChoices()) {
      const btn = h(
        'button',
        {
          class: 'btn',
          style: 'justify-content:flex-start;height:auto;padding:8px 12px;text-align:left',
          onclick: () => close(c.value),
        },
        h('div', { style: 'flex:1' },
          h('div', { style: 'font-weight:600', text: c.label }),
          h('div', { class: 'faint', style: 'font-size:.8em;margin-top:2px', text: c.note }),
        ),
        c.experimental
          ? h('span', { class: 'badge warning', text: t('experimental') })
          : c.requires
            ? h('span', { class: 'badge', text: '插件' })
            : h('span', { class: 'badge success', text: '内置' }),
      );
      list.append(btn);
    }
    const dialog = h(
      'div',
      { class: 'dialog', style: 'width:min(500px,92vw)' },
      h('h3', { text: '选择导出格式' }),
      h('p', { style: 'margin-bottom:4px', text: t('typstMultiFormatHint') }),
      list,
      h('div', { class: 'dialog-actions' },
        h('button', { class: 'btn', text: t('cancel'), onclick: () => close(null) }),
      ),
    );
    backdrop.append(dialog);
    backdrop.addEventListener('click', (e) => {
      if (e.target === backdrop) close(null);
    });
    document.body.append(backdrop);
  });
}

/** 执行所选导出格式；filePath 为空时弹出保存对话框（仅 HTML/DOCX）。 */
export async function performExport(
  host: AppHost,
  source: ExportSource,
  choice: string,
  filePath?: string | null,
): Promise<void> {
  try {
    switch (choice) {
      case 'html': {
        const out =
          filePath ??
          (await pickSavePath(`${source.title}.html`, [{ name: 'HTML', extensions: ['html'] }]));
        if (!out) return;
        toast(`已导出：${await api.exportHtml(source.title, source.html, undefined, out, source.baseDir)}`, 'success');
        return;
      }
      case 'docx': {
        const out =
          filePath ??
          (await pickSavePath(`${source.title}.docx`, [{ name: 'Word', extensions: ['docx'] }]));
        if (!out) return;
        toast(`已导出：${await api.exportDocxLight(source.title, source.html, source.frontmatter, out, source.baseDir)}`, 'success');
        return;
      }
      case 'pdf': {
        const out =
          filePath ?? (await pickSavePath(`${source.title}.pdf`, [{ name: 'PDF', extensions: ['pdf'] }]));
        if (!out) return;
        try {
          // 优先无头 Edge/Chrome 直接产出 PDF 文件，不经打印对话框
          await api.exportPdfHeadless(source.title, source.html, undefined, out);
          toast(`已导出：${out}`, 'success');
        } catch (e) {
          // 无可用 Edge/Chrome 时才回退打印流程（打印对话框中可选「另存为 PDF」）
          toast(`直接导出 PDF 失败（${String(e)}），已回退到打印方式`, 'info');
          const doc = await api.exportPdfWebView(source.title, source.html);
          printHtml(source.title, doc);
        }
        return;
      }
      case 'typst-pdf':
      case 'typst-svg':
      case 'typst-png':
      case 'typst-html': {
        const format = choice.split('-')[1];
        await runTypstExport(host, source, format, format === 'html');
        return;
      }
      default:
        toast(`未知导出格式：${choice}`, 'error');
    }
  } catch (e) {
    toast(`导出失败：${String(e)}`, 'error');
  }
}
