import './style.css';
import { api, isTauri, listenEvent } from './api';
import type { AppHost } from './host';
import { setLanguage, t } from './i18n';
import { Router } from './router';
import { applyTheme, isEffectiveDark, watchSystemTheme } from './theme/theme';
import type { AppConfig, AppView, DocumentTab, RecentFile } from './types';
import { h, pickSavePath, showDialog, toast } from './ui';
import { ConvertView } from './views/ConvertView';
import { EditorView } from './views/EditorView';
import { HomeView } from './views/HomeView';
import { SettingsView } from './views/SettingsView';

const DEFAULT_CONFIG: AppConfig = {
  language: 'zhCn',
  theme: 'system',
  uiFontScale: 'normal',
  defaultWorkMode: 'split',
  showTocOnStartup: true,
  editorSyntaxHighlight: true,
  previewRefreshMode: 'debounce',
  previewDebounceMs: 800,
  editorFontSize: 14,
  previewZoom: 1,
  editorSplitRatio: 0.5,
  defaultExportDir: null,
  largeDocThresholdKb: 500,
  defaultPdfEngine: 'webView',
  defaultWordMode: 'basic',
  defaultTypstFormat: 'pdf',
  pluginUpdateChannel: 'stable',
  pluginMirror: null,
  autoCheckPluginUpdates: true,
  assocSelected: [],
  assocCustom: [],
};

/** Markdown 类扩展名（按 Markdown 渲染） */
const MARKDOWN_EXTS = new Set(['md', 'markdown', 'mdown', 'mkd']);

/** 已知文本/代码扩展名（源码模式打开，按扩展名高亮） */
export const TEXT_EXTS = new Set([
  'txt', 'log', 'csv', 'tsv',
  'json', 'jsonc', 'yaml', 'yml', 'toml', 'xml', 'ini', 'conf', 'config', 'cfg', 'env', 'properties',
  'html', 'htm', 'css', 'scss', 'js', 'mjs', 'cjs', 'jsx', 'ts', 'tsx', 'vue', 'svelte',
  'py', 'pyi', 'rs', 'go', 'c', 'h', 'cpp', 'hpp', 'java', 'sql', 'sh', 'ps1', 'bat',
]);

class App implements AppHost {
  config: AppConfig = { ...DEFAULT_CONFIG };
  router = new Router();
  tabs: DocumentTab[] = [];
  activeTabId: string | null = null;
  private topbar: HTMLElement;
  private viewHost: HTMLElement;
  private homeView: HomeView;
  private editorView: EditorView;
  private convertView: ConvertView;
  private settingsView: SettingsView;
  private navButtons = new Map<AppView, HTMLButtonElement>();

  get activeTab(): DocumentTab | null {
    return this.tabs.find((t) => t.id === this.activeTabId) ?? null;
  }

  constructor() {
    this.topbar = this.buildTopbar();
    this.viewHost = h('div', { style: 'flex:1;display:flex;min-height:0;min-width:0' });
    const root = document.getElementById('app')!;
    root.append(this.topbar, this.viewHost);

    this.homeView = new HomeView(this);
    this.editorView = new EditorView(this);
    this.convertView = new ConvertView(this);
    this.settingsView = new SettingsView(this);

    this.router.onChange((view) => this.renderView(view));
    this.renderNav();
    this.installGlobalEvents();
    void this.init();
  }

  private buildTopbar(): HTMLElement {
    const nav = h('header', { class: 'topbar' });
    const tabs: [AppView, string][] = [
      ['home', '🏠'],
      ['editor', '✏️'],
      ['convert', '🔄'],
      ['settings', '⚙️'],
    ];
    for (const [view, icon] of tabs) {
      const btn = h('button', {
        class: 'nav-tab',
        onclick: () => this.navigate(view),
      }, h('span', { text: icon }), h('span', { text: t(view) }));
      this.navButtons.set(view, btn);
      nav.append(btn);
    }
    nav.append(
      h('div', { class: 'spacer' }),
      h('span', { class: 'badge', text: `v${__APP_VERSION__}` }),
      h('button', {
        class: 'btn icon ghost theme-toggle',
        text: '☾',
        title: t('switchTheme'),
        onclick: () => {
          // 按「当前生效主题」取反，确保跟随系统模式下每次点击都有可见变化
          this.updateConfig({ theme: isEffectiveDark(this.config.theme) ? 'light' : 'dark' });
        },
      }),
    );
    return nav;
  }

  /** 同步顶栏主题切换按钮的图标与当前生效主题一致。 */
  private updateThemeToggleIcon() {
    const btn = this.topbar.querySelector<HTMLButtonElement>('.theme-toggle');
    if (btn) btn.textContent = isEffectiveDark(this.config.theme) ? '☀' : '☾';
  }

  private async init() {
    try {
      this.config = await api.getConfig();
    } catch (e) {
      console.warn('load config failed, using defaults', e);
    }
    this.applyConfig();
    if (isTauri()) {
      listenEvent<string>('open-path', (path) => { void this.openPath(path); }).catch(() => {});
      listenEvent<AppConfig>('config-changed', (cfg) => {
        this.config = cfg;
        this.applyConfig();
        window.dispatchEvent(new CustomEvent('rustmd:config-changed'));
      }).catch(() => {});
      listenEvent<[string, string]>('plugin-installed', () => {
        this.convertView.refresh();
      }).catch(() => {});
      listenEvent<[string, string]>('plugin-uninstalled', () => {
        this.convertView.refresh();
      }).catch(() => {});
    }
    this.renderNav();
    this.renderView(this.router.current);
    if (isTauri()) {
      const initial = await api.getInitialPath().catch(() => null);
      if (initial) await this.openPath(initial);
    }
    watchSystemTheme(() => this.applyConfig());
  }

  private applyConfig() {
    setLanguage(this.config.language);
    applyTheme(this.config.theme, this.config.uiFontScale);
    document.documentElement.style.setProperty('--editor-font-size', String(this.config.editorFontSize));
    this.updateThemeToggleIcon();
    this.renderNav();
  }

  private renderNav() {
    for (const [view, btn] of this.navButtons) {
      btn.classList.toggle('active', this.router.current === view);
      const label = btn.querySelector('span:last-child');
      if (label) label.textContent = t(view);
    }
  }

  private renderView(view: AppView) {
    this.renderNav();
    this.viewHost.replaceChildren();
    switch (view) {
      case 'home':
        this.homeView.refresh();
        this.viewHost.append(this.homeView.element);
        break;
      case 'editor':
        void this.editorView.render();
        this.viewHost.append(this.editorView.element);
        break;
      case 'convert':
        this.convertView.refresh();
        this.viewHost.append(this.convertView.element);
        break;
      case 'settings':
        this.settingsView.render();
        this.viewHost.append(this.settingsView.element);
        break;
    }
  }

  navigate(view: AppView) {
    this.router.navigate(view);
  }

  showSettings(section?: string) {
    this.settingsView.show((section as 'general' | 'plugins') ?? 'general');
    this.navigate('settings');
  }

  async updateConfig(patch: Partial<AppConfig>) {
    this.config = { ...this.config, ...patch };
    this.applyConfig();
    window.dispatchEvent(new CustomEvent('rustmd:config-changed'));
    try {
      this.config = await api.updateConfig(patch);
      this.applyConfig();
      // IPC 确认后再同步一次，保证设置页/编辑器状态与持久化值一致
      window.dispatchEvent(new CustomEvent('rustmd:config-changed'));
    } catch (e) {
      toast(`保存设置失败：${String(e)}`, 'error');
    }
  }

  async getRecentFiles(): Promise<RecentFile[]> {
    try {
      return await api.getRecentFiles();
    } catch {
      return [];
    }
  }

  async refreshRecent() {
    await this.homeView.refresh();
  }

  onTabChanged() {
    this.editorView.render();
    this.editorView.renderTabsBar();
  }

  newTab() {
    const tab = this.createTab({
      path: null,
      title: '未命名文档',
      content: '',
      encoding: 'UTF-8',
      eol: 'LF',
      hasBom: false,
      readOnly: false,
      fileType: 'markdown',
    });
    this.tabs.push(tab);
    this.activeTabId = tab.id;
    this.navigate('editor');
    this.onTabChanged();
  }

  private createTab(init: Partial<DocumentTab> & { title: string; content: string; fileType: DocumentTab['fileType'] }): DocumentTab {
    return {
      id: crypto.randomUUID(),
      path: null,
      encoding: 'UTF-8',
      eol: 'LF',
      hasBom: false,
      dirty: false,
      mode: this.config.defaultWorkMode,
      scrollTop: 0,
      cursorLine: 1,
      anchors: [],
      toc: [],
      frontmatter: [],
      readOnly: false,
      viewScroll: 0,
      ...init,
    };
  }

  async openPath(path: string) {
    if (!path) return;
    const existing = this.tabs.find((t) => t.path === path);
    if (existing) {
      this.activeTabId = existing.id;
      this.navigate('editor');
      this.onTabChanged();
      return;
    }
    const name = path.split(/[\\/]/).pop() ?? path;
    try {
      const info = await api.pathInfo(path);
      if (!info.exists) {
        toast(`文件不存在：${path}`, 'error');
        return;
      }
      const lower = name.toLowerCase();
      const isPdf = lower.endsWith('.pdf');
      const ext = lower.includes('.') ? (lower.split('.').pop() ?? '') : '';
      // Markdown 类按 Markdown 渲染；其余（文本/代码/未知文本格式）以源码模式打开并按扩展名高亮
      const fileType: DocumentTab['fileType'] = info.isDir
        ? 'folder'
        : isPdf
          ? 'pdf'
          : MARKDOWN_EXTS.has(ext)
            ? 'markdown'
            : 'text';
      let content = '';
      let encoding = 'UTF-8';
      let eol = 'LF';
      let hasBom = false;
      let size = info.size;
      if (fileType === 'markdown' || fileType === 'text') {
        const file = await api.readTextFile(path);
        content = file.content;
        encoding = file.encoding;
        eol = file.eol;
        hasBom = file.hasBom;
        size = new TextEncoder().encode(content).length;
      }
      const tab = this.createTab({
        path, title: name, content, encoding, eol, hasBom,
        readOnly: isPdf || info.isDir,
        fileType,
        // HTML 文件默认网页渲染预览；其余文本/代码文件直接源码
        mode: fileType === 'markdown'
          ? this.config.defaultWorkMode
          : isPdf || info.isDir
            ? this.config.defaultWorkMode
            : ext === 'html' || ext === 'htm'
              ? 'reading'
              : 'source',
      });
      this.tabs.push(tab);
      this.activeTabId = tab.id;
      this.navigate('editor');
      this.onTabChanged();
      if (isTauri() && !info.isDir) {
        await api.addRecent(path, name, size);
      }
    } catch (e) {
      toast(`打开文件失败：${String(e)}`, 'error');
    }
  }

  async saveTab(tab: DocumentTab, saveAs = false): Promise<boolean> {
    if (tab.readOnly) return true;
    let target = tab.path;
    if (!target || saveAs) {
      target = await pickSavePath(tab.title, [
        { name: 'Markdown', extensions: ['md', 'markdown'] },
        { name: 'Plain Text', extensions: ['txt'] },
      ]);
      if (!target) return false;
    }
    try {
      await api.writeTextFile(target, tab.content, tab.encoding, tab.eol, tab.hasBom);
      tab.path = target;
      tab.title = target.split(/[\\/]/).pop() ?? tab.title;
      tab.dirty = false;
      this.editorView.renderTabsBar();
      this.editorView.render();
      toast(`${t('statusSaved')}：${tab.title}`, 'success');
      return true;
    } catch (e) {
      toast(`保存失败：${String(e)}`, 'error');
      return false;
    }
  }

  async closeTab(id: string): Promise<void> {
    const idx = this.tabs.findIndex((t) => t.id === id);
    if (idx < 0) return;
    const tab = this.tabs[idx];
    if (tab.dirty) {
      const choice = await showDialog(t('unsavedTitle'), t('unsavedDesc', { name: tab.title }), [
        { label: t('save'), value: 'save', primary: true },
        { label: t('dontSave'), value: 'discard', danger: true },
        { label: t('cancel'), value: 'cancel' },
      ]);
      if (choice === 'cancel') return;
      if (choice === 'save' && !(await this.saveTab(tab))) return;
    }
    this.tabs.splice(idx, 1);
    if (this.activeTabId === id) {
      this.activeTabId = this.tabs[Math.min(idx, this.tabs.length - 1)]?.id ?? null;
      if (this.tabs.length === 0) this.navigate('home');
    }
    this.onTabChanged();
    await this.refreshRecent();
  }

  private installGlobalEvents() {
    document.addEventListener('keydown', (e) => {
      const mod = e.ctrlKey || e.metaKey;
      if (!mod) return;
      const key = e.key.toLowerCase();
      if (key === 's') {
        e.preventDefault();
        if (this.activeTab) void this.saveTab(this.activeTab, e.shiftKey);
      } else if (key === 'o') {
        e.preventDefault();
        void this.homeView.openFiles();
      } else if (key === 'n') {
        e.preventDefault();
        this.newTab();
      } else if (key === ',') {
        e.preventDefault();
        this.showSettings();
      } else if (key === 'e' && this.router.current === 'editor' && this.activeTab?.fileType === 'markdown') {
        // Ctrl/Cmd+E 切换阅读/编辑（走 setMode 保证状态栏高亮同步）
        e.preventDefault();
        const tab = this.activeTab;
        this.editorView.setMode(tab.mode === 'reading' ? 'split' : 'reading');
      } else if (key === 'w' && this.router.current === 'editor' && this.activeTabId) {
        // Ctrl/Cmd+W 关闭标签
        e.preventDefault();
        void this.closeTab(this.activeTabId);
      } else if (key === 't' && this.router.current === 'editor') {
        // Ctrl/Cmd+T 聚焦插入工具栏
        e.preventDefault();
        this.editorView.element.querySelector<HTMLButtonElement>('.toolbar .tool-btn')?.focus();
      } else if (key === '=' || key === '+') {
        e.preventDefault();
        void this.updateConfig({ previewZoom: Math.min(2, +(this.config.previewZoom + 0.1).toFixed(2)) });
      } else if (key === '-') {
        e.preventDefault();
        void this.updateConfig({ previewZoom: Math.max(0.5, +(this.config.previewZoom - 0.1).toFixed(2)) });
      } else if (key === '0') {
        e.preventDefault();
        void this.updateConfig({ previewZoom: 1 });
      } else if (key === 'p' && this.router.current === 'editor') {
        e.preventDefault();
        const select = this.editorView.element.querySelector<HTMLSelectElement>('.toolbar select');
        if (select) { select.value = 'print'; select.dispatchEvent(new Event('change')); }
      }
    });
    window.addEventListener('beforeunload', (e) => {
      if (this.tabs.some((t) => t.dirty)) {
        e.preventDefault();
        e.returnValue = '';
      }
    });
    window.addEventListener('dragover', (e) => e.preventDefault());
    window.addEventListener('drop', (e) => {
      e.preventDefault();
      const paths = Array.from(e.dataTransfer?.files ?? []).map((f) => (f as File & { path?: string }).path ?? '').filter(Boolean);
      for (const p of paths) void this.openPath(p);
    });
    window.addEventListener('wheel', (e) => {
      if (!e.ctrlKey || this.router.current !== 'editor') return;
      e.preventDefault();
      const next = Math.max(0.5, Math.min(2, this.config.previewZoom + (e.deltaY < 0 ? 0.05 : -0.05)));
      void this.updateConfig({ previewZoom: next });
    }, { passive: false });
    // 兜底：scrollIntoView/focus 会连带滚动隐藏溢出的 body，多标签溢出时造成整窗右移。
    // 捕获阶段监听一切滚动，一旦根节点出现横向偏移立即归零（不影响内部滚动容器）。
    window.addEventListener('scroll', () => {
      if (document.documentElement.scrollLeft !== 0) document.documentElement.scrollLeft = 0;
      if (document.body.scrollLeft !== 0) document.body.scrollLeft = 0;
    }, true);
  }
}

new App();
