import { api } from '../api';
import { ensurePlugin, performExport, pickExportFormat, type ExportSource } from '../exportActions';
import { t } from '../i18n';
import { clear, elideMiddle, formatSize, formatTime, h, pickFiles, pickSavePath, toast } from '../ui';
import type { AppHost } from '../host';

const SAMPLE_MD = `# rustmd 语法样例

> 本地优先、跨平台、轻量化的 Markdown 编辑预览与转换工作台。

## 标题与文本

支持 **加粗**、*斜体*、~~删除线~~、\`行内代码\` 以及 [链接](https://www.example.com)。

## 列表

- 项目一
- 项目二
  - 子项目

1. 有序列表一
2. 有序列表二

- [x] 已完成
- [ ] 待办事项

## 代码块

\`\`\`rust
fn main() {
    println!("Hello, rustmd!");
}
\`\`\`

## 表格

| 功能 | 状态 |
|---|---|
| 双向定点跳转 | ✅ |
| 编码探测 | ✅ |
| 自包含 HTML 导出 | ✅ |

## 数学公式

行内公式：$E = mc^2$

块公式：

$$
\\int_{-\\infty}^{\\infty} e^{-x^2} dx = \\sqrt{\\pi}
$$

## 图表

\`\`\`mermaid
flowchart LR
  A[Markdown] --> B[预览]
  B --> C[导出]
\`\`\`

## 表情

:smile: :rocket: :sparkles: :heart:
`;

export class HomeView {
  readonly element: HTMLElement;
  private mainArea: HTMLElement;
  private activeTab: 'mdToFiles' | 'filesToMd' = 'mdToFiles';
  private recent: Awaited<ReturnType<typeof api.getRecentFiles>> = [];

  constructor(private host: AppHost) {
    const sidebar = h('aside', { class: 'home-sidebar' });
    sidebar.append(
      h('div', { class: 'brand' }, h('h1', { text: 'rustmd' }), h('p', { text: '轻量 Markdown 编辑与转换工作台' })),
      h('button', { class: 'btn primary', text: `📂  ${t('openFile')}`, onclick: () => this.openFiles() }),
      h('button', { class: 'btn', text: `📝  ${t('newDoc')}`, onclick: () => this.host.newTab() }),
      h('button', { class: 'btn', text: `🗂  ${t('openFolder')}`, onclick: () => this.openFolder() }),
      h(
        'div',
        { class: 'side-links' },
        h('button', { text: `📖  ${t('sampleFile')}`, onclick: () => this.openSample() }),
        h('button', { text: `🔗  ${t('bindAssoc')}`, onclick: () => this.bindAssoc() }),
        h('button', { text: `🎨  ${t('switchTheme')}`, onclick: () => this.toggleTheme() }),
        h('button', { text: `🌐  ${t('website')}`, onclick: () => api.openExternal('https://github.com/likangcai/rustmd').catch(() => {}) }),
        h('button', { text: `🔒  ${t('privacy')}`, onclick: () => toast('纯本地运行，不收集任何用户数据', 'info') }),
        h('button', { text: `⬆️  ${t('checkUpdate')}`, onclick: () => this.checkUpdate() }),
      ),
    );
    this.mainArea = h('main', { class: 'home-main' });
    this.element = h('div', { class: 'home-shell' }, sidebar, this.mainArea);
    this.render();
    this.refresh();
  }

  async refresh() {
    this.recent = await this.host.getRecentFiles();
    this.renderMain();
  }

  private render() {
    this.renderMain();
  }

  private renderMain() {
    clear(this.mainArea);
    const tabBar = h(
      'div',
      { class: 'tabs' },
      h('button', {
        class: `tab ${this.activeTab === 'mdToFiles' ? 'active' : ''}`,
        text: t('mdToFiles'),
        onclick: () => { this.activeTab = 'mdToFiles'; this.renderMain(); },
      }),
      h('button', {
        class: `tab ${this.activeTab === 'filesToMd' ? 'active' : ''}`,
        text: t('filesToMd'),
        onclick: () => { this.activeTab = 'filesToMd'; this.renderMain(); },
      }),
    );
    const gear = h('button', {
      class: 'btn icon ghost',
      title: t('settings'),
      text: '⚙',
      onclick: () => this.host.showSettings(),
    });
    this.mainArea.append(h('div', { class: 'home-header' }, tabBar, h('div', { class: 'spacer' }), gear));

    const dz = h('div', {
      class: 'dropzone',
      onclick: () => this.onDropzoneClick(),
      ondragover: (e: DragEvent) => { e.preventDefault(); dz.classList.add('dragover'); },
      ondragleave: () => dz.classList.remove('dragover'),
      ondrop: (e: DragEvent) => {
        e.preventDefault();
        dz.classList.remove('dragover');
        const paths = Array.from(e.dataTransfer?.files ?? []).map((f) => (f as File & { path?: string }).path ?? '');
        if (paths.length) this.handleDropped(paths.filter(Boolean));
      },
    });
    dz.append(
      h('div', { class: 'dz-icon', text: this.activeTab === 'mdToFiles' ? '📤' : '📥' }),
      h('div', { class: 'dz-title', text: t('dropHere') }),
      h('div', {
        class: 'dz-hint',
        text: this.activeTab === 'mdToFiles'
          ? 'Markdown → HTML / Word / PDF / Typst PDF·SVG·PNG（HTML 实验性）'
          : 'Word / Excel / PPT / EPUB / PDF / 笔记格式 → Markdown',
      }),
    );
    this.mainArea.append(dz);

    const panel = h('section', { class: 'panel' });
    const head = h(
      'div',
      { class: 'panel-head' },
      h('span', { text: t('recentDocs') }),
      h('div', { class: 'actions' }, h('button', {
        class: 'btn sm ghost',
        text: t('clearRecords'),
        onclick: async () => {
          this.recent = await api.clearRecent();
          this.renderMain();
        },
      })),
    );
    panel.append(head);
    if (this.recent.length === 0) {
      panel.append(h('div', { class: 'empty-state', text: t('noRecent') }));
    } else {
      const table = h('table', { class: 'recent-table' });
      table.append(
        h('tr', {}, h('th', { text: '文件名' }), h('th', { text: '路径' }), h('th', { text: '时间' }), h('th', { text: '大小' }), h('th', {})),
      );
      for (const r of this.recent) {
        const tr = h('tr', {
          onclick: () => { if (r.path) this.host.openPath(r.path); },
        });
        tr.append(
          h('td', { class: 'col-name', text: r.name, title: r.path }),
          h('td', { class: 'col-path', text: elideMiddle(r.path, 72), title: r.path }),
          h('td', { class: 'col-time', text: formatTime(r.openedAt) }),
          h('td', { class: 'col-size', text: formatSize(r.size) }),
          h('td', {}, h('button', {
            class: 'btn sm ghost',
            text: '×',
            title: '移除',
            onclick: async (e: MouseEvent) => {
              e.stopPropagation();
              this.recent = await api.removeRecent(r.path);
              this.renderMain();
            },
          })),
        );
        table.append(tr);
        api.pathExists(r.path).then((exists) => {
          if (!exists) tr.classList.add('missing');
        }).catch(() => {});
      }
      panel.append(table);
    }
    this.mainArea.append(panel);
  }

  private async onDropzoneClick() {
    if (this.activeTab === 'mdToFiles') {
      const paths = await pickFiles(true, [{ name: 'Markdown', extensions: ['md', 'markdown', 'mdown', 'mkd'] }]);
      if (paths.length) this.handleDropped(paths);
    } else {
      const paths = await pickFiles(true);
      if (paths.length) this.handleDropped(paths);
    }
  }

  private async handleDropped(paths: string[]) {
    if (this.activeTab === 'mdToFiles') {
      const choice = await pickExportFormat();
      if (!choice) return;
      for (const path of paths) {
        const source = await this.loadExportSource(path);
        if (source) await performExport(this.host, source, choice);
      }
      return;
    }
    await this.startConvertToMd(paths);
  }

  private async loadExportSource(path: string): Promise<ExportSource | null> {
    try {
      const file = await api.readTextFile(path);
      const parsed = await api.parseMarkdown(file.content);
      const sepIdx = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
      return {
        path,
        title: path.split(/[\\/]/).pop() ?? 'document',
        html: parsed.html,
        frontmatter: parsed.frontmatter,
        baseDir: sepIdx >= 0 ? path.slice(0, sepIdx) : undefined,
      };
    } catch (e) {
      toast(`读取失败：${String(e)}`, 'error');
      return null;
    }
  }

  private async startConvertToMd(paths: string[]) {
    const once = async () => {
      const jobs = await api.convertToMd(paths);
      toast(`已加入转换队列：${jobs.length} 个文件`, 'success');
      this.host.navigate('convert');
    };
    try {
      await once();
    } catch (e) {
      const msg = String(e);
      if (msg.includes('PLUGIN_REQUIRED:convert_md')) {
        if (await ensurePlugin(this.host, '文件转 MD', 'convert_md')) {
          await once();
        }
      } else {
        toast(msg, 'error');
      }
    }
  }

  async openFiles() {
    const paths = await pickFiles(true, [
      { name: 'Supported', extensions: ['md', 'markdown', 'mdown', 'mkd', 'txt', 'pdf'] },
    ]);
    for (const p of paths) await this.host.openPath(p);
  }

  private async openFolder() {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === 'string') await this.host.openPath(dir);
  }

  private async openSample() {
    const name = 'rustmd-syntax-sample.md';
    const savePath = await pickSavePath(name, [{ name: 'Markdown', extensions: ['md'] }]);
    if (!savePath) return;
    await api.writeTextFile(savePath, SAMPLE_MD, 'UTF-8', 'LF', false);
    await this.host.openPath(savePath);
  }

  private async bindAssoc() {
    try {
      const msg = await api.registerFileAssoc();
      toast(msg, 'success');
    } catch (e) {
      toast(`绑定失败：${String(e)}，请在系统默认应用中手动设置`, 'error');
    }
  }

  private toggleTheme() {
    const next = this.host.config.theme === 'dark' ? 'light' : 'dark';
    this.host.updateConfig({ theme: next });
  }

  private async checkUpdate() {
    try {
      const info = await api.checkUpdate();
      toast(`${info.message}（当前 ${info.currentVersion}）`, info.available ? 'success' : 'info');
    } catch (e) {
      toast(`检查更新失败：${String(e)}`, 'error');
    }
  }
}
