import { api, listenEvent } from '../api';
import { ensurePlugin, openOutputDir, performExport, pickExportFormat, type ExportSource } from '../exportActions';
import { t } from '../i18n';
import type { ConvertJob } from '../types';
import { clear, h, pickFiles, toast } from '../ui';
import type { AppHost } from '../host';

export class ConvertView {
  readonly element: HTMLElement;
  private tab: 'mdToFiles' | 'filesToMd' = 'filesToMd';
  private content: HTMLElement;
  private jobs: ConvertJob[] = [];
  private pluginInstalled = false;

  constructor(private host: AppHost) {
    this.content = h('div', { style: 'display:flex;flex-direction:column;gap:18px;flex:1;min-height:0' });
    this.element = h('div', { class: 'convert-shell' }, this.content);
    listenEvent<{ jobs: ConvertJob[] }>('convert-progress', (payload) => {
      if (payload.jobs) this.jobs = payload.jobs;
      this.render();
    }).catch(() => {});
    this.refresh();
  }

  async refresh() {
    try {
      const cards = await api.listPlugins();
      this.pluginInstalled = cards.some(
        (c) => c.manifest.id === 'convert_md' && c.status.kind === 'installed',
      );
      this.jobs = await api.getConvertJobs();
    } catch {}
    this.render();
  }

  private render() {
    clear(this.content);
    const tabBar = h(
      'div',
      { class: 'tabs' },
      h('button', {
        class: `tab ${this.tab === 'mdToFiles' ? 'active' : ''}`,
        text: t('mdToFiles'),
        onclick: () => { this.tab = 'mdToFiles'; this.render(); },
      }),
      h('button', {
        class: `tab ${this.tab === 'filesToMd' ? 'active' : ''}`,
        text: t('filesToMd'),
        onclick: () => { this.tab = 'filesToMd'; this.render(); },
      }),
    );
    this.content.append(tabBar);

    const grid = h('div', { class: 'convert-grid' });
    grid.append(this.buildCard('mdToFiles'));
    grid.append(this.buildCard('filesToMd'));
    this.content.append(grid);

    const queue = h('section', { class: 'panel' });
    queue.append(h('div', { class: 'panel-head' }, h('span', { text: '转换队列' }), h('span', { class: 'badge', text: `${this.jobs.length}` })));
    if (this.jobs.length === 0) {
      queue.append(h('div', { class: 'empty-state', text: '暂无任务' }));
    } else {
      const list = h('div', { class: 'job-list', style: 'padding:12px' });
      for (const job of this.jobs) {
        const badgeClass = {
          pending: '', running: 'accent', success: 'success', failed: 'danger', cancelled: '',
        }[job.status];
        const label = {
          pending: '等待中', running: '转换中', success: '成功', failed: '失败', cancelled: '已取消',
        }[job.status];
        const row = h('div', { class: 'job-row' });
        row.append(
          h('span', { class: 'job-name', text: job.input.split(/[\\/]/).pop() ?? job.input, title: job.input }),
          h('span', { class: `badge ${badgeClass}`, text: label }),
        );
        if (job.error) row.append(h('span', { class: 'faint', text: job.error, title: job.error }));
        if (job.status === 'failed') {
          row.append(h('button', { class: 'btn sm', text: t('retry'), onclick: () => api.retryConvert(job.id) }));
        }
        if (job.status === 'pending' || job.status === 'running') {
          row.append(h('button', { class: 'btn sm', text: '取消', onclick: () => api.cancelConvert(job.id) }));
        }
        if (job.status === 'success' && job.output) {
          row.append(h('button', {
            class: 'btn sm',
            text: t('openOutputDir'),
            onclick: () => void openOutputDir(job.output!),
          }));
        }
        list.append(row);
      }
      queue.append(list);
    }
    this.content.append(queue);
  }

  private buildCard(which: 'mdToFiles' | 'filesToMd'): HTMLElement {
    const active = this.tab === which;
    const card = h('div', {
      class: 'convert-card',
      style: active ? 'border-color:var(--accent)' : '',
    });
    card.append(
      h('h3', { text: which === 'mdToFiles' ? t('mdToFiles') : t('filesToMd') }),
      h('div', {
        class: 'dropzone',
        onclick: () => void this.pick(which),
        ondragover: (e: DragEvent) => e.preventDefault(),
        ondrop: (e: DragEvent) => {
          e.preventDefault();
          const paths = Array.from(e.dataTransfer?.files ?? []).map((f) => (f as File & { path?: string }).path ?? '').filter(Boolean);
          if (paths.length) void this.handle(which, paths);
        },
      },
        h('div', { class: 'dz-icon', text: which === 'mdToFiles' ? '📤' : '📥' }),
        h('div', { class: 'dz-title', text: t('dropHere') }),
      ),
    );
    card.append(
      h('div', { class: 'format-chips' }, ...(which === 'mdToFiles'
        ? [
            { text: 'HTML', cls: 'badge success' },
            { text: 'Word (.docx)', cls: 'badge success' },
            { text: 'WebView PDF', cls: 'badge success' },
            { text: 'Typst PDF', cls: 'badge accent' },
            { text: 'Typst SVG', cls: 'badge accent' },
            { text: 'Typst PNG', cls: 'badge accent' },
            { text: 'Typst HTML (实验性)', cls: 'badge warning' },
          ]
        : [
            ...['Word', 'Excel', 'PPT', 'RTF', 'EPUB', 'CSV', 'ODT', 'HTML', 'PDF', 'TXT']
              .map((fmt) => ({ text: fmt, cls: 'badge' })),
            { text: t('noteFormats'), cls: 'badge accent' },
          ]
      ).map((f) => h('span', { class: f.cls, text: f.text }))),
    );
    if (which === 'filesToMd' && !this.pluginInstalled) {
      card.append(
        h('div', { class: 'plugin-warning' },
          h('span', { class: 'badge warning', text: t('installPluginFirst') }),
          h('button', { class: 'btn sm primary', text: t('goPluginManager'), onclick: () => this.host.showSettings('plugins') }),
        ),
      );
    }
    return card;
  }

  private async pick(which: 'mdToFiles' | 'filesToMd') {
    const paths = which === 'mdToFiles'
      ? await pickFiles(true, [{ name: 'Markdown', extensions: ['md', 'markdown', 'mdown', 'mkd'] }])
      : await pickFiles(true);
    if (paths.length) await this.handle(which, paths);
  }

  private async loadExportSource(path: string): Promise<ExportSource | null> {
    try {
      const file = await api.readTextFile(path);
      const parsed = await api.parseMarkdown(file.content);
      const sep = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
      return {
        path,
        title: path.split(/[\\/]/).pop() ?? 'document',
        html: parsed.html,
        frontmatter: parsed.frontmatter,
        baseDir: sep >= 0 ? path.slice(0, sep) : undefined,
      };
    } catch (e) {
      toast(`读取失败 ${path}: ${String(e)}`, 'error');
      return null;
    }
  }

  private async handle(which: 'mdToFiles' | 'filesToMd', paths: string[]) {
    if (which === 'mdToFiles') {
      const choice = await pickExportFormat();
      if (!choice) return;
      for (const path of paths) {
        const source = await this.loadExportSource(path);
        if (source) await performExport(this.host, source, choice);
      }
      return;
    }
    const once = async () => {
      const jobs = await api.convertToMd(paths);
      this.jobs = jobs;
      toast(`已加入转换队列：${jobs.length} 项`, 'success');
      this.render();
    };
    try {
      await once();
    } catch (e) {
      if (String(e).includes('PLUGIN_REQUIRED:convert_md')) {
        if (await ensurePlugin(this.host, '文件转 MD', 'convert_md')) {
          await once();
        }
      } else toast(String(e), 'error');
    }
  }
}
