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
const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'ico', 'avif']);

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
  /** 配置写入序号与在途计数：防止快速连续调参时旧响应/旧广播覆盖新值 */
  private configSeq = 0;
  private appliedConfigSeq = 0;
  private pendingConfigWrites = 0;
  /** 并发打开同一路径时防重入（pathInfo/readTextFile 之前先占位） */
  private openingPaths = new Set<string>();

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
        // 本窗口自身发起的写入已由 updateConfig 按序号应用，忽略乱序广播
        if (this.pendingConfigWrites > 0) return;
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

  /** 同步导航按钮：active 态与文案；编辑器入口按当前工作模式动态显示「预览/编辑」。 */
  renderNav() {
    for (const [view, btn] of this.navButtons) {
      btn.classList.toggle('active', this.router.current === view);
      const label = btn.querySelector('span:last-child');
      if (!label) continue;
      if (view === 'editor' && this.router.current === 'editor' && this.activeTab) {
        // 阅读模式显示「预览」，编辑/源码模式显示「编辑」
        label.textContent = this.activeTab.mode === 'reading' ? '预览' : '编辑';
      } else {
        label.textContent = t(view);
      }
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
    const seq = ++this.configSeq;
    this.config = { ...this.config, ...patch };
    this.applyConfig();
    window.dispatchEvent(new CustomEvent('rustmd:config-changed'));
    this.pendingConfigWrites++;
    try {
      const saved = await api.updateConfig(patch);
      // 仅当没有更新的写入在途时才回填服务端返回值，避免旧响应覆盖新值
      if (seq > this.appliedConfigSeq && seq === this.configSeq) {
        this.appliedConfigSeq = seq;
        this.config = saved;
        this.applyConfig();
        window.dispatchEvent(new CustomEvent('rustmd:config-changed'));
      }
    } catch (e) {
      // 最新写入失败时拉取持久化配置纠偏，避免乐观 patch 永久残留在内存中
      if (seq === this.configSeq) {
        try {
          this.config = await api.getConfig();
          this.appliedConfigSeq = seq;
          this.applyConfig();
          window.dispatchEvent(new CustomEvent('rustmd:config-changed'));
        } catch {
          // 连读取也失败时保留当前内存配置
        }
      }
      toast(`保存设置失败：${String(e)}`, 'error');
    } finally {
      this.pendingConfigWrites--;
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
      // 新建文档默认进入编辑模式，避免落在阅读模式下还要手动切换
      mode: 'split',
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
    // 归一化：剥离 file:// URI 与 Windows 长路径前缀（\\?\ 及其归一化形态 //?/），
    // 统一分隔符——否则最近列表/标签去重/提示展示出现多种混合格式
    path = path
      .replace(/^file:\/\/\//, '')
      .replace(/^\\\\\?\\/, '')
      .replace(/^\/\/\?\//, '')
      .replace(/\\/g, '/');
    const existing = this.tabs.find((t) => t.path === path);
    if (existing) {
      this.activeTabId = existing.id;
      this.navigate('editor');
      this.onTabChanged();
      return;
    }
    if (this.openingPaths.has(path)) return;
    this.openingPaths.add(path);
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
      // 图片为高频格式，直接内置预览（无需插件）；低频格式才走预览插件路由
      const isImage = !info.isDir && !isPdf && IMAGE_EXTS.has(ext);
      // Markdown 类按 Markdown 渲染；其余（文本/代码/未知文本格式）以源码模式打开并按扩展名高亮
      const fileType: DocumentTab['fileType'] = info.isDir
        ? 'folder'
        : isPdf
          ? 'pdf'
          : isImage
            ? 'image'
            : MARKDOWN_EXTS.has(ext)
              ? 'markdown'
              : 'text';
      let content = '';
      let encoding = 'UTF-8';
      let eol = 'LF';
      let hasBom = false;
      let size = info.size;
      // 内置不处理的扩展名先查预览插件路由：已安装 → 插件渲染自包含 HTML；
      // 未安装 → 提示安装并回退文本打开；无路由 → 照旧文本打开
      if (!isImage && !info.isDir && !isPdf && !MARKDOWN_EXTS.has(ext) && ext !== 'html' && ext !== 'htm') {
        try {
          const route = await api.getPreviewRoute(ext);
          if (route?.installed) {
            const res = await api.previewFileWithPlugin(path);
            const dup = this.tabs.find((t) => t.path === path);
            if (dup) { this.activeTabId = dup.id; this.navigate('editor'); this.onTabChanged(); return; }
            const tab = this.createTab({
              path, title: name, content: res.html, encoding: 'UTF-8', eol: 'LF', hasBom: false,
              readOnly: true, fileType: 'text', previewHtml: true, mode: 'reading',
            });
            this.tabs.push(tab);
            this.activeTabId = tab.id;
            this.navigate('editor');
            this.onTabChanged();
            toast(`已使用 ${res.pluginName} 插件预览`, 'success');
            return;
          }
          if (route && !route.installed) {
            toast(`安装 ${route.pluginName} 插件可预览该格式，已以文本方式打开`, 'info');
          }
        } catch (e) {
          toast(`预览插件执行失败：${String(e)}`, 'error');
        }
      }
      if (fileType === 'markdown' || fileType === 'text') {
        const file = await api.readTextFile(path);
        content = file.content;
        encoding = file.encoding;
        eol = file.eol;
        hasBom = file.hasBom;
        size = new TextEncoder().encode(content).length;
      }
      const dup = this.tabs.find((t) => t.path === path);
      if (dup) { this.activeTabId = dup.id; this.navigate('editor'); this.onTabChanged(); return; }
      const tab = this.createTab({
        path, title: name, content, encoding, eol, hasBom,
        readOnly: isPdf || info.isDir || isImage,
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
    } finally {
      this.openingPaths.delete(path);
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
    // 快照本次待写内容：IPC 期间若用户继续输入，不能把新内容误标为已保存
    const snapshot = tab.content;
    try {
      await api.writeTextFile(target, snapshot, tab.encoding, tab.eol, tab.hasBom);
      tab.path = target;
      tab.title = target.split(/[\\/]/).pop() ?? tab.title;
      const changedDuringSave = tab.content !== snapshot;
      tab.dirty = changedDuringSave;
      this.editorView.renderTabsBar();
      this.editorView.render();
      if (changedDuringSave) {
        toast('保存期间有新输入，请再次保存', 'info');
      } else {
        toast(`${t('statusSaved')}：${tab.title}`, 'success');
      }
      return !changedDuringSave;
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
    // 捕获阶段监听一切滚动：
    //  1) html/body 出现横向偏移立即归零；
    //  2) 布局容器（本不应横向滚动）被 scrollIntoView/focus 程序化滚动时归零，
    //     并在控制台报告来源，便于 DevTools 定位（编辑器/预览/标签栏等合法滚动容器不受影响）。
    const layoutSelectors = ['#app', '.editor-shell', '.editor-body', '.editor-main', '.editor-host', '.preview-pane'];
    let lastDiagToast = 0;
    window.addEventListener('scroll', (ev) => {
      const target = ev.target;
      if (!(target instanceof HTMLElement) || target.scrollLeft === 0) return;
      const isRoot = target === document.documentElement || target === document.body;
      const isLayout = layoutSelectors.some((sel) => target.matches(sel));
      if (isRoot || isLayout) {
        const culprit = `${target.id || target.className} (scrollLeft=${target.scrollLeft})`;
        console.warn(`[rustmd] 已拦截横向滚动: ${culprit}`);
        target.scrollLeft = 0;
        // 临时诊断：拦截到布局偏移时弹提示 + 写入 diag.log，帮助定位残余的右移来源（节流 2s）
        const now = Date.now();
        if (now - lastDiagToast > 2000) {
          lastDiagToast = now;
          toast(`已拦截布局偏移: ${culprit}`, 'info', 5000);
          api.appendDiagLog(`v${__APP_VERSION__} ${culprit}`).catch(() => {});
        }
      }
    }, true);
  }
}

new App();
