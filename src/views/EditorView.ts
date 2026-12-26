import DOMPurify from 'dompurify';
import { api, listenEvent } from '../api';
import { CodeEditor } from '../editor/cm';
import { buildToolbar } from '../editor/toolbar';
import type { InsertContext } from '../editor/insertMenu';
import { t } from '../i18n';
import { PdfViewer } from '../preview/pdfViewer';
import { PreviewRenderer } from '../preview/render';
import { ScrollSync } from '../sync/scroll';
import { computeTabScrollLeft } from '../sync/tabScroll';
import { applyTheme, isEffectiveDark } from '../theme/theme';
import { FileTree } from '../tree/FileTree';
import { TocPanel } from '../toc/TocPanel';
import type { DocumentTab, TocItem, WorkMode } from '../types';
import { performExport, pickExportFormat, type ExportSource } from '../exportActions';
import { clear, h, pickDirectory, pickFiles, showDialog, toast } from '../ui';
import type { AppHost } from '../host';

export class EditorView {
  readonly element: HTMLElement;
  private tabsBar: HTMLElement;
  private toolbar: HTMLElement;
  private sidebar: HTMLElement;
  private sidebarSeg: HTMLElement;
  private sidebarContent: HTMLElement;
  private editorPane: HTMLElement;
  private editorHost: HTMLElement;
  private previewPane: HTMLElement;
  private previewScroll: HTMLElement;
  private previewDoc: HTMLElement;
  private splitter: HTMLElement;
  private htmlHost: HTMLElement;
  private htmlFrame: HTMLIFrameElement;
  private pdfHost: HTMLElement;
  private imageHost: HTMLElement;
  private statusLeft: HTMLElement;
  private statusRight: HTMLElement;
  private zoomSlider: HTMLInputElement;
  private sliderDragging = false;
  private tabsWrap: HTMLElement;
  private tabScrollLeft: HTMLButtonElement;
  private tabScrollRight: HTMLButtonElement;
  private tabsAdd: HTMLButtonElement;
  private tabResizeObserver: ResizeObserver | null = null;

  private editor: CodeEditor | null = null;
  private preview: PreviewRenderer;
  private pdfViewer: PdfViewer | null = null;
  private sync: ScrollSync;
  private tocPanel: TocPanel;
  private fileTree: FileTree;
  private sidebarMode: 'toc' | 'tree' = 'toc';
  private sidebarVisible = true;
  private debounceTimer: number | null = null;
  private switching = false;
  private enabledSync = true;
  private lastRenderedTabId = '';
  private unlistenExternal: (() => void) | null = null;

  constructor(private host: AppHost) {
    this.tabsBar = h('div', { class: 'editor-tabs' });
    this.tabScrollLeft = h('button', {
      class: 'tabs-scroll-btn left',
      text: '‹',
      title: '向左滚动标签',
      onclick: () => this.scrollTabsBy(-280),
    });
    this.tabScrollRight = h('button', {
      class: 'tabs-scroll-btn right',
      text: '›',
      title: '向右滚动标签',
      onclick: () => this.scrollTabsBy(280),
    });
    this.tabsAdd = h('button', {
      class: 'tabs-add',
      text: '+',
      title: t('newDoc'),
      onclick: () => this.host.newTab(),
    });
    // 新建按钮固定在滚动条之外，确保标签过多时依然常驻可见
    this.tabsWrap = h('div', { class: 'tabs-wrap' },
      this.tabScrollLeft, this.tabsBar, this.tabScrollRight, this.tabsAdd);
    this.installTabScrollInteraction();
    this.toolbar = h('div', { class: 'toolbar' });
    this.editorHost = h('div', { class: 'editor-host' });
    this.editorPane = h('div', { class: 'editor-pane' }, this.editorHost);
    this.previewDoc = h('div', { class: 'preview-doc' });
    this.previewScroll = h('div', { class: 'preview-scroll', onclick: (e) => this.onPreviewClick(e) }, this.previewDoc);
    this.pdfHost = h('div', { class: 'editor-pane hidden' });
    this.imageHost = h('div', { class: 'image-viewer hidden' });
    // HTML 文件阅读模式：iframe 沙箱渲染网页效果
    this.htmlFrame = h('iframe', {
      class: 'html-frame',
      sandbox: 'allow-scripts',
      title: 'HTML 预览',
    }) as HTMLIFrameElement;
    this.htmlHost = h('div', { class: 'html-host hidden' }, this.htmlFrame);
    this.previewPane = h('div', { class: 'preview-pane' }, this.previewScroll);
    this.preview = new PreviewRenderer(this.previewDoc);
    // 可拖拽分栏：编辑区宽度占比持久化（0.2–0.8），任意窗口宽度自适应
    this.splitter = h('div', { class: 'pane-splitter', title: '拖动调整分栏宽度' });
    this.splitter.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      const main = this.splitter.parentElement as HTMLElement;
      const rect = main.getBoundingClientRect();
      document.body.classList.add('splitting');
      const onMove = (ev: PointerEvent) => {
        this.applySplitRatio((ev.clientX - rect.left) / rect.width);
      };
      const onUp = () => {
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        document.body.classList.remove('splitting');
        const ratio = Number(this.editorPane.style.flexBasis.replace('%', '')) / 100;
        if (Number.isFinite(ratio) && ratio > 0) {
          void this.host.updateConfig({ editorSplitRatio: ratio });
        }
      };
      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
    });
    // 双击分隔条复位 50/50（拖拽比例会持久化，双击提供快速还原入口）
    this.splitter.addEventListener('dblclick', () => {
      this.applySplitRatio(0.5);
      void this.host.updateConfig({ editorSplitRatio: 0.5 });
    });

    this.tocPanel = new TocPanel((item) => this.jumpToToc(item));
    this.fileTree = new FileTree((path) => this.host.openPath(path));
    this.sidebarSeg = h('div', { class: 'seg' });
    this.sidebarContent = h('div', { class: 'sidebar-content' });
    this.sidebar = h('aside', { class: 'sidebar-panel' }, h('div', { class: 'sidebar-head' }, this.sidebarSeg), this.sidebarContent);

    this.statusLeft = h('div', { class: 'status-left', style: 'display:flex;gap:10px;align-items:center' });
    this.statusRight = h('div', { class: 'status-right', style: 'display:flex;gap:6px;align-items:center' });
    this.zoomSlider = h('input', {
      type: 'range',
      min: '0.5',
      max: '2.0',
      step: '0.05',
      value: String(this.host.config.previewZoom),
      title: '预览缩放',
      oninput: (e: Event) => {
        // 拖动过程中仅本地应用，避免每次 input 都触发 IPC 与全局事件风暴
        const val = Number((e.target as HTMLInputElement).value);
        this.applyZoom(val);
        window.dispatchEvent(new CustomEvent('rustmd:preview-zoom', { detail: val }));
      },
      onchange: (e: Event) => {
        const val = Number((e.target as HTMLInputElement).value);
        this.sliderDragging = false;
        void this.host.updateConfig({ previewZoom: val });
      },
      onpointerdown: () => { this.sliderDragging = true; },
      onpointerup: () => { this.sliderDragging = false; },
    }) as HTMLInputElement;
    // 兜底：指针在滑块外释放时恢复状态栏刷新
    window.addEventListener('pointerup', () => {
      if (this.sliderDragging) {
        this.sliderDragging = false;
        this.renderStatus();
      }
    });

    const statusbar = h(
      'div',
      { class: 'statusbar' },
      this.statusLeft,
      h('div', { class: 'spacer' }),
      this.statusRight,
    );
    const body = h('div', { class: 'editor-body' }, this.sidebar, h('div', { class: 'editor-main' }, this.editorPane, this.splitter, this.previewPane, this.pdfHost, this.imageHost, this.htmlHost));
    this.element = h('div', { class: 'editor-shell' }, this.tabsWrap, this.toolbar, body, statusbar);

    this.sync = new ScrollSync({
      editorTopLine: () => this.editor?.getTopLine() ?? 1,
      previewScrollTop: () => this.previewScroll.scrollTop,
      onEditorScroll: (y) => {
        this.sync.runProgrammatic(() => { this.previewScroll.scrollTop = y; });
      },
      onPreviewScroll: (line) => {
        const tab = this.host.activeTab;
        if (!tab) return;
        this.sync.runProgrammatic(() => this.editor?.scrollToLine(line, false, false));
        this.tocPanel.scrollSpy(this.previewScroll);
      },
    });

    this.renderToolbar();
    this.renderSidebarHead();
    this.listenExternalChanges();
    this.listenConfigChanges();
  }

  private renderToolbar() {
    this.toolbar.replaceChildren();
    const actions = h('div', { style: 'display:flex;gap:6px;align-items:center;padding:0 6px' });
    const fileMenu = h('select', {
      class: 'select',
      style: 'height:26px;font-size:.85em',
      onchange: (e: Event) => {
        const val = (e.target as HTMLSelectElement).value;
        (e.target as HTMLSelectElement).value = '';
        void this.onFileAction(val);
      },
    });
    for (const [value, label] of [
      ['', '文件 ▾'],
      ['open', t('openFile')],
      ['save', t('save')],
      ['saveAs', t('saveAs')],
      ['export', `导出…（含 Typst PDF/SVG/PNG）`],
      ['print', t('print')],
      ['addFolder', t('openFolder')],
    ] as const) {
      fileMenu.append(h('option', { value, text: label }));
    }
    actions.append(fileMenu);
    this.toolbar.append(actions, h('div', { class: 'sep' }), buildToolbar(() => this.insertCtx()));
    this.toolbar.append(
      h('div', { class: 'spacer' }),
      h('button', { class: 'tool-btn', text: '↻', title: '手动刷新预览', onclick: () => this.refreshPreview() }),
    );
  }

  /** 插入菜单上下文：编辑器不可用（如 PDF/文件夹视图）时返回 null。 */
  private insertCtx(): InsertContext | null {
    const ed = this.editor;
    const tab = this.host.activeTab;
    if (!ed || !tab || tab.readOnly) return null;
    return {
      editor: ed,
      toc: tab.toc,
      insert: (text) => ed.insertText(text),
      wrap: (prefix, suffix, placeholder) => ed.wrapSelection(prefix, suffix, placeholder),
    };
  }

  private renderSidebarHead() {
    this.sidebarSeg.replaceChildren(
      h('button', {
        class: ` ${this.sidebarMode === 'toc' ? 'active' : ''}`,
        text: t('toc'),
        onclick: () => { this.sidebarMode = 'toc'; this.renderSidebarHead(); this.renderSidebarBody(); },
      }),
      h('button', {
        class: ` ${this.sidebarMode === 'tree' ? 'active' : ''}`,
        text: t('fileTree'),
        onclick: () => { this.sidebarMode = 'tree'; this.renderSidebarHead(); this.renderSidebarBody(); },
      }),
    );
  }

  private renderSidebarBody() {
    this.sidebarContent.replaceChildren(
      this.sidebarMode === 'toc' ? this.tocPanel.element : this.fileTree.element,
    );
  }

  async render() {
    this.renderTabsBar();
    this.renderToolbar();
    this.renderSidebarHead();
    this.renderSidebarBody();
    const tab = this.host.activeTab;
    if (!tab) {
      this.editorPane.classList.add('hidden');
      this.previewPane.classList.add('hidden');
      this.pdfHost.classList.add('hidden');
      this.imageHost.classList.add('hidden');
      this.htmlHost.classList.add('hidden');
      // 关闭全部标签后清空侧边栏残留的旧文档目录并收起侧栏，
      // 避免「点击编辑按钮看到上一个文档的目录、实际窗口无数据」的错位
      this.tocPanel.setItems([]);
      this.sidebarVisible = false;
      this.sidebar.classList.add('collapsed');
      this.renderStatus();
      return;
    }
    const tabChanged = this.lastRenderedTabId !== tab.id;
    this.lastRenderedTabId = tab.id;
    this.switching = true;

    if (!this.editor) {
      this.editor = new CodeEditor(this.editorHost, tab.content, {
        onChange: (content) => this.onEditorChange(content),
        onCursor: (line) => {
          const active = this.host.activeTab;
          if (active) active.cursorLine = line;
          this.renderStatus();
        },
        onScroll: () => {
          const active = this.host.activeTab;
          if (active) active.scrollTop = this.editor?.getScrollTop() ?? 0;
        },
      }, { syntaxHighlight: this.host.config.editorSyntaxHighlight, fontSize: this.host.config.editorFontSize, lineWrap: tab.fileType === 'markdown' });
      this.sync.attach(this.editor.view.scrollDOM, this.previewScroll);
    } else {
      this.editor.setContent(tab.content);
    }
    const tabExt = tab.path?.slice(tab.path.lastIndexOf('.') + 1).toLowerCase() ?? null;
    void this.editor.setSyntaxState(
      this.host.config.editorSyntaxHighlight,
      tab.fileType === 'markdown' ? { kind: 'markdown' } : { kind: 'code', ext: tabExt },
    );
    this.editor.setFontSize(this.host.config.editorFontSize);
    this.editor.setReadOnly(tab.readOnly);
    // 编辑器跨标签复用，换行模式必须随文件类型切换（Markdown 换行 / 代码横向滚动）
    this.editor.setLineWrap(tab.fileType === 'markdown');
    this.switching = false;

    this.applyMode(tab.mode);
    this.applyZoom(this.host.config.previewZoom);
    this.sidebarVisible = tab.fileType === 'folder' ? true : this.host.config.showTocOnStartup;
    this.sidebar.classList.toggle('collapsed', !this.sidebarVisible);
    // 状态栏刷新必须在 sidebarVisible 更新之后：目录按钮高亮依赖最新侧栏状态
    this.renderStatus();
    // 导航入口的「预览/编辑」文案随工作模式同步
    this.host.renderNav();
    this.editorHost.classList.toggle('txt-editor', tab.fileType === 'text');

    if (tab.fileType === 'folder') {
      this.sidebarMode = 'tree';
      this.renderSidebarHead();
      this.renderSidebarBody();
      this.editorPane.classList.add('hidden');
      this.previewPane.classList.add('hidden');
      this.pdfHost.classList.add('hidden');
      this.imageHost.classList.add('hidden');
      if (tab.path) await this.fileTree.load(tab.path);
    } else if (tab.fileType === 'pdf' && tab.path) {
      this.imageHost.classList.add('hidden');
      this.pdfHost.classList.remove('hidden');
      if (!this.pdfViewer) this.pdfViewer = new PdfViewer(this.pdfHost);
      await this.pdfViewer.load(tab.path);
    } else if (tab.fileType === 'image' && tab.path) {
      // 内置图片预览：data URI 装载，居中展示
      this.pdfHost.classList.add('hidden');
      this.imageHost.classList.remove('hidden');
      const imgExt = tab.path.slice(tab.path.lastIndexOf('.') + 1).toLowerCase();
      const imgMime = `image/${imgExt === 'jpg' ? 'jpeg' : imgExt === 'ico' ? 'x-icon' : imgExt}`;
      const img = h('img', { class: 'image-view', title: tab.title }) as HTMLImageElement;
      img.src = await api.readFileBase64(tab.path, imgMime);
      if (this.host.activeTabId !== tab.id) return;
      this.imageHost.replaceChildren(img);
      return;
    } else {
      this.pdfHost.classList.add('hidden');
      this.imageHost.classList.add('hidden');
      if (tabChanged) this.previewScroll.scrollTop = 0;
      await this.refreshPreview();
    }

    // await 期间可能已切换到别的标签：此后不得用旧标签污染当前视图
    if (this.host.activeTabId !== tab.id) return;
    if (tab.path && tab.fileType === 'markdown') {
      api.watchFile(tab.path).catch(() => {});
    }
    if (tabChanged && tab.fileType === 'markdown') {
      const sep = Math.max(tab.path?.lastIndexOf('/') ?? -1, tab.path?.lastIndexOf('\\') ?? -1);
      this.fileTree.load(sep >= 0 ? tab.path!.slice(0, sep) : '').catch(() => {});
    }
    this.renderStatus();
    requestAnimationFrame(() => {
      if (tabChanged && tab.scrollTop > 0) {
        this.editor?.setScrollTop(tab.scrollTop);
      }
    });
  }

  /** 标签栏横向滚动交互：滚轮横滚 + 溢出箭头 + 激活标签自动定位。 */
  private installTabScrollInteraction() {
    this.tabsBar.addEventListener('wheel', (e) => {
      const delta = Math.abs(e.deltaY) > Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
      if (delta !== 0 && this.tabsBar.scrollWidth > this.tabsBar.clientWidth) {
        e.preventDefault();
        this.tabsBar.scrollLeft += delta;
      }
    }, { passive: false });
    this.tabsBar.addEventListener('scroll', () => this.updateTabScrollButtons(), { passive: true });
    if (typeof ResizeObserver !== 'undefined') {
      this.tabResizeObserver = new ResizeObserver(() => {
        this.updateTabScrollButtons();
        this.scrollActiveTabIntoView();
      });
      this.tabResizeObserver.observe(this.tabsBar);
    }
    window.addEventListener('resize', () => {
      this.updateTabScrollButtons();
      this.scrollActiveTabIntoView();
    });
  }

  private scrollTabsBy(dx: number) {
    this.tabsBar.scrollBy({ left: dx, behavior: 'smooth' });
  }

  private updateTabScrollButtons() {
    const el = this.tabsBar;
    const max = el.scrollWidth - el.clientWidth;
    const overflow = max > 4;
    this.tabScrollLeft.classList.toggle('visible', overflow && el.scrollLeft > 4);
    this.tabScrollRight.classList.toggle('visible', overflow && el.scrollLeft < max - 4);
  }

  private scrollActiveTabIntoView() {
    const active = this.tabsBar.querySelector<HTMLElement>('.doc-tab.active');
    if (!active) return;
    const el = this.tabsBar;
    // 用 getBoundingClientRect 计算相对滚动容器的位置，不依赖 offsetParent
    const barRect = el.getBoundingClientRect();
    const activeRect = active.getBoundingClientRect();
    const left = activeRect.left - barRect.left + el.scrollLeft;
    const right = left + activeRect.width;
    // 同步定位：平滑滚动会被 onEditorChange 的高频 renderTabsBar 打断，
    // 导致激活标签长时间停在视口外（此前"致命 bug"的根因之一）
    const next = computeTabScrollLeft(el.scrollLeft, left, right, el.clientWidth);
    if (next !== el.scrollLeft) {
      el.scrollLeft = next;
      this.updateTabScrollButtons();
    }
  }

  renderTabsBar() {
    this.tabsBar.replaceChildren();
    for (const tab of this.host.tabs) {
      const node = h('div', {
        class: `doc-tab ${tab.id === this.host.activeTabId ? 'active' : ''}`,
        onclick: () => {
          if (this.host.activeTabId !== tab.id) {
            this.host.activeTabId = tab.id;
            this.host.onTabChanged();
          }
        },
        onauxclick: (e: MouseEvent) => {
          if (e.button === 1) void this.host.closeTab(tab.id);
        },
      });
      node.append(
        h('span', { text: tab.fileType === 'pdf' ? '📕' : tab.fileType === 'folder' ? '📁' : tab.fileType === 'text' ? '📃' : '📄' }),
        h('span', { class: 'tab-title', text: tab.title, title: tab.path?.replace(/\\/g, '/') ?? tab.title }),
      );
      if (tab.dirty) node.append(h('span', { class: 'dirty-dot' }));
      node.append(h('button', {
        class: 'tab-close',
        text: '×',
        title: '关闭',
        onclick: (e: MouseEvent) => { e.stopPropagation(); void this.host.closeTab(tab.id); },
      }));
      this.tabsBar.append(node);
    }
    // 渲染后保证激活标签可见，并刷新溢出箭头状态
    this.updateTabScrollButtons();
    this.scrollActiveTabIntoView();
    requestAnimationFrame(() => {
      this.updateTabScrollButtons();
      this.scrollActiveTabIntoView();
    });
  }

  private applyMode(mode: WorkMode) {
    const tab = this.host.activeTab;
    const isPdf = tab?.fileType === 'pdf';
    const isImage = tab?.fileType === 'image';
    const isTxt = tab?.fileType === 'text';
    const isFolder = tab?.fileType === 'folder';
    const ext = tab?.path?.slice(tab.path.lastIndexOf('.') + 1).toLowerCase() ?? '';
    const isHtml = isTxt && (ext === 'html' || ext === 'htm');
    // text 非 html 没有阅读视图：reading 一律按源码显示，避免编辑区空白；
    // 预览插件产出的 HTML 标签（previewHtml）例外，reading 即沙箱预览
    const effectiveMode: WorkMode = isTxt && !isHtml && !tab?.previewHtml && mode === 'reading' ? 'source' : mode;
    const readingHtml = (isHtml || tab?.previewHtml === true) && effectiveMode === 'reading';
    this.toolbar.style.display = !isPdf && !isFolder && !isImage && effectiveMode !== 'reading' ? 'flex' : 'none';
    this.editorPane.classList.toggle('hidden', isPdf || isFolder || isImage || effectiveMode === 'reading');
    this.previewPane.classList.toggle('hidden', isPdf || isFolder || isTxt || isImage || effectiveMode === 'source');
    this.imageHost.classList.toggle('hidden', !isImage);
    // HTML 文件阅读模式 → 沙箱 iframe 渲染网页
    this.htmlHost.classList.toggle('hidden', !readingHtml);
    if (readingHtml && tab) this.htmlFrame.srcdoc = tab.content;
    // 分隔条仅在左右双栏同时可见（split 模式）时显示
    const panesVisible =
      !this.editorPane.classList.contains('hidden') && !this.previewPane.classList.contains('hidden');
    this.splitter.classList.toggle('hidden', !panesVisible);
    // 单栏模式（源码/阅读）下面板必须占满整窗：清除分栏时设置的固定 flex-basis，恢复 CSS flex:1
    if (panesVisible) {
      this.applySplitRatio(this.host.config.editorSplitRatio);
    } else {
      this.editorPane.style.flex = '';
    }
    this.sidebar.classList.toggle('collapsed', !this.sidebarVisible || isPdf || isImage);
    this.enabledSync = effectiveMode === 'split' && tab?.fileType === 'markdown';
    this.sync.setEnabled(this.enabledSync);
  }

  /** 应用编辑区分栏比例（编辑区宽度占比，0.2–0.8），预览区占满剩余空间。 */
  private applySplitRatio(ratio: number) {
    if (!Number.isFinite(ratio)) {
      return;
    }
    const clamped = Math.min(0.8, Math.max(0.2, ratio));
    this.editorPane.style.flex = `0 0 ${(clamped * 100).toFixed(2)}%`;
  }

  private applyZoom(zoom: number) {
    // 使用 CSS zoom 整体缩放预览（Chromium 布局式缩放），
    // 避免 font-size 缩放导致 Mermaid SVG / KaTeX 固定宽度元素溢出错位
    this.previewDoc.style.setProperty('zoom', String(zoom));
    this.zoomSlider.value = String(zoom);
    const pct = this.statusRight.querySelector<HTMLElement>('.zoom-pct');
    if (pct) pct.textContent = `${Math.round(zoom * 100)}%`;
  }

  private onEditorChange(content: string) {
    if (this.switching) return;
    const tab = this.host.activeTab;
    if (!tab || tab.readOnly) return;
    tab.content = content;
    tab.dirty = true;
    this.renderTabsBar();
    this.renderStatus();
    const cfg = this.host.config;
    const isLarge = content.length / 1024 > cfg.largeDocThresholdKb;
    if (isLarge && cfg.previewRefreshMode === 'realtime') {
      toast('大文档已自动降级为停笔刷新', 'info');
      this.host.updateConfig({ previewRefreshMode: 'debounce' });
    }
    if (cfg.previewRefreshMode === 'manual') return;
    if (this.debounceTimer !== null) clearTimeout(this.debounceTimer);
    const delay = isLarge ? Math.max(cfg.previewDebounceMs, 1000) : cfg.previewDebounceMs;
    if (cfg.previewRefreshMode === 'realtime' && !isLarge) {
      void this.refreshPreview();
    } else {
      this.debounceTimer = window.setTimeout(() => void this.refreshPreview(), delay);
    }
  }

  async refreshPreview() {
    const tab = this.host.activeTab;
    if (!tab || tab.fileType !== 'markdown') return;
    try {
      const parsed = await api.parseMarkdown(tab.content);
      if (this.host.activeTabId !== tab.id) return;
      tab.anchors = parsed.anchors;
      tab.toc = parsed.toc;
      tab.frontmatter = parsed.frontmatter;
      this.sync.setAnchors(parsed.anchors);
      this.tocPanel.setItems(parsed.toc);
      const sep = Math.max(tab.path?.lastIndexOf('/') ?? -1, tab.path?.lastIndexOf('\\') ?? -1);
      const baseDir = sep >= 0 ? tab.path!.slice(0, sep) : null;
      await this.preview.mount(parsed.html, parsed.frontmatter, {
        baseDir,
        showGutter: tab.mode === 'split',
        toc: tab.toc,
        onJumpToLine: (line) => this.editor?.scrollToLine(line, true),
      });
      this.renderStatus();
    } catch (e) {
      toast(`解析失败：${String(e)}`, 'error');
    }
  }

  private onPreviewClick(e: MouseEvent) {
    const target = e.target as HTMLElement;
    const link = target.closest('a');
    if (!link) return;
    const href = link.getAttribute('href') ?? '';
    if (href.startsWith('#')) {
      e.preventDefault();
      const id = decodeURIComponent(href.slice(1));
      const el = document.getElementById(id);
      if (el) {
        const line = Number(el.closest('.md-block')?.getAttribute('data-source-line') ?? '0');
        if (line > 0) this.editor?.scrollToLine(line, true);
        el.scrollIntoView({ behavior: 'smooth', block: 'start' });
        this.preview.flashBlock(el.closest('.md-block')?.id ?? '');
      }
    } else if (href.startsWith('http://') || href.startsWith('https://')) {
      e.preventDefault();
      api.openExternal(href).catch(() => {});
    }
  }

  private jumpToToc(item: TocItem) {
    const tab = this.host.activeTab;
    if (!tab) return;
    if (tab.mode === 'reading') {
      const el = document.getElementById(item.anchorId);
      el?.scrollIntoView({ behavior: 'smooth', block: 'start' });
      if (el) this.preview.flashBlock(el.closest('.md-block')?.id ?? '');
    } else {
      this.editor?.scrollToLine(item.sourceLine, true);
      const el = document.getElementById(item.anchorId);
      if (el) {
        this.sync.runProgrammatic(() => {
          this.previewScroll.scrollTop =
            el.getBoundingClientRect().top - this.previewScroll.getBoundingClientRect().top + this.previewScroll.scrollTop - 12;
        });
      }
    }
    this.tocPanel.setActive(item.anchorId);
  }

  private renderStatus() {
    const tab = this.host.activeTab;
    // 拖动缩放滑块期间跳过重建，避免打断拖动与渲染抖动
    if (this.sliderDragging) return;
    clear(this.statusLeft);
    clear(this.statusRight);
    if (!tab) {
      this.statusLeft.append(h('span', { text: t('statusReady') }));
      return;
    }
    const lines = tab.content.split('\n').length;
    const words = tab.content.trim() ? tab.content.trim().split(/\s+/).length : 0;
    this.statusLeft.append(
      h('span', { class: 'status-item', text: `${lines} ${t('lines')}` }),
      h('span', { class: 'status-item', text: `${words} ${t('words')}` }),
      h('span', { class: 'status-item', text: `Ln ${tab.cursorLine}` }),
      h('span', { class: 'status-item', text: tab.dirty ? `● ${t('statusModified')}` : t('statusSaved') }),
    );
    this.statusRight.append(
      h('span', { class: 'status-item', text: `${tab.encoding || 'UTF-8'} · ${tab.eol || 'LF'}` }),
      h('div', { class: 'sep' }),
    );
    // 模式按钮组仅对 Markdown 有意义：text/pdf/folder 文件强制单一视图，
    // 显示「阅读模式高亮 + 导航编辑高亮」的假不一致会让用户误以为状态错乱
    const isMarkdown = tab.fileType === 'markdown';
    if (isMarkdown) {
      this.statusRight.append(
        h('button', {
          class: `status-btn ${tab.mode === 'reading' ? 'active' : ''}`,
          text: t('readingMode'),
          onclick: () => this.setMode('reading'),
        }),
        h('button', {
          class: `status-btn ${tab.mode === 'split' ? 'active' : ''}`,
          text: t('editMode'),
          onclick: () => this.setMode('split'),
        }),
        h('button', {
          class: `status-btn ${tab.mode === 'source' ? 'active' : ''}`,
          text: t('sourceMode'),
          onclick: () => this.setMode('source'),
        }),
        h('div', { class: 'sep' }),
      );
    } else if (tab.fileType === 'text') {
      const textExt = tab.path?.slice(tab.path.lastIndexOf('.') + 1).toLowerCase() ?? '';
      const isHtmlFile = textExt === 'html' || textExt === 'htm' || tab.previewHtml === true;
      if (isHtmlFile) {
        this.statusRight.append(
          h('button', {
            class: `status-btn ${tab.mode === 'reading' ? 'active' : ''}`,
            text: '网页预览',
            onclick: () => this.setMode('reading'),
          }),
          h('button', {
            class: `status-btn ${tab.mode !== 'reading' ? 'active' : ''}`,
            text: t('sourceMode'),
            onclick: () => this.setMode('source'),
          }),
          h('div', { class: 'sep' }),
        );
      } else {
        this.statusRight.append(
          h('span', { class: 'status-item', text: t('sourceMode') }),
          h('div', { class: 'sep' }),
        );
      }
    }
    this.statusRight.append(
      h('button', {
        class: `status-btn ${this.sidebarVisible ? 'active' : ''}`,
        text: t('toc'),
        title: t('toc'),
        onclick: () => {
          // 参考 mdput：状态栏「目录」按钮展开/收缩左侧目录面板
          this.sidebarVisible = !this.sidebarVisible;
          this.sidebar.classList.toggle('collapsed', !this.sidebarVisible);
          this.renderStatus();
        },
      }),
      h('button', {
        class: 'status-btn',
        text: isEffectiveDark(this.host.config.theme) ? '☀' : '☾',
        title: t('switchTheme'),
        onclick: () => {
          // 按「当前生效主题」取反，跟随系统模式下每次点击都有可见变化
          this.host.updateConfig({ theme: isEffectiveDark(this.host.config.theme) ? 'light' : 'dark' });
        },
      }),
      h('span', { class: 'status-item zoom-pct', text: `${Math.round(this.host.config.previewZoom * 100)}%` }),
      this.zoomSlider,
    );
  }

  /** 切换工作模式（阅读/编辑/源码），供状态栏与快捷键共用，保证高亮一致。 */
  setMode(mode: WorkMode) {
    const tab = this.host.activeTab;
    if (!tab) return;
    if (tab.fileType === 'pdf' || tab.fileType === 'image') return;
    tab.scrollTop = this.editor?.getScrollTop() ?? 0;
    tab.mode = mode;
    this.applyMode(mode);
    // 任何模式切换后都刷新预览（gutter/布局随模式变化）并让编辑器重新测量，
    // 防止面板宽度变化后内容没有自适应而向右扩展
    void this.refreshPreview();
    requestAnimationFrame(() => this.editor?.view.requestMeasure());
    this.renderStatus();
    this.host.renderNav();
  }

  private async onFileAction(action: string) {
    const tab = this.host.activeTab;
    if (!tab) return;
    switch (action) {
      case 'open': {
        const paths = await pickFiles(true, [{ name: 'Supported', extensions: ['md', 'markdown', 'txt', 'pdf'] }]);
        for (const p of paths) await this.host.openPath(p);
        break;
      }
      case 'save':
        await this.host.saveTab(tab);
        break;
      case 'saveAs':
        await this.host.saveTab(tab, true);
        break;
      case 'addFolder': {
        const dir = await pickDirectory();
        if (dir) {
          this.sidebarMode = 'tree';
          this.renderSidebarHead();
          this.renderSidebarBody();
          await this.fileTree.load(dir);
          this.sidebarVisible = true;
          this.sidebar.classList.remove('collapsed');
          this.renderStatus();
        }
        break;
      }
      case 'export': {
        const choice = await pickExportFormat();
        if (!choice) return;
        if (choice.startsWith('typst-')) {
          if (!tab.path) {
            toast('使用 Typst 导出前请先保存文档', 'error');
            return;
          }
          // Typst 导出读取磁盘文件，需先保存；HTML/DOCX/PDF 直接用预览 DOM，无需落盘
          if (tab.dirty && !(await this.host.saveTab(tab))) return;
        }
        // 导出前强制全量刷新，避免默认停笔延迟下导出旧预览 DOM
        await this.refreshPreview();
        const sep = Math.max(tab.path?.lastIndexOf('/') ?? -1, tab.path?.lastIndexOf('\\') ?? -1);
        const source: ExportSource = {
          path: tab.path ?? '',
          title: tab.title.replace(/\.(md|markdown|mdown|mkd|txt)$/i, ''),
          html: this.preview.getCleanHtml(),
          frontmatter: tab.frontmatter,
          baseDir: sep >= 0 ? tab.path!.slice(0, sep) : undefined,
        };
        await performExport(this.host, source, choice);
        break;
      }
      case 'print': {
        await this.refreshPreview();
        const doc = await api.exportPdfWebView(tab.title, this.preview.getCleanHtml());
        const iframe = document.createElement('iframe');
        iframe.style.display = 'none';
        iframe.srcdoc = DOMPurify.sanitize(doc, { WHOLE_DOCUMENT: true, ADD_TAGS: ['style'] });
        document.body.append(iframe);
        iframe.onload = () => {
          iframe.contentWindow?.focus();
          iframe.contentWindow?.print();
          setTimeout(() => iframe.remove(), 5000);
        };
        break;
      }
    }
  }

  private listenExternalChanges() {
    listenEvent<{ path: string }>('file-changed-externally', async ({ path }) => {
      const tab = this.host.tabs.find((x) => x.path === path);
      if (!tab || tab.dirty) return;
      const choice = await showDialog(t('externalChange'), path, [
        { label: t('reload'), value: 'reload', primary: true },
        { label: t('ignore'), value: 'ignore' },
      ]);
      if (choice === 'reload') {
        const file = await api.readTextFile(path);
        tab.content = file.content;
        tab.encoding = file.encoding;
        tab.eol = file.eol;
        tab.hasBom = file.hasBom;
        if (this.host.activeTabId === tab.id) await this.render();
      }
    }).then((fn) => { this.unlistenExternal = fn; }).catch(() => {});
  }

  private listenConfigChanges() {
    window.addEventListener('rustmd:config-changed', () => {
      const cfg = this.host.config;
      this.editor?.setSyntaxHighlight(cfg.editorSyntaxHighlight);
      this.editor?.setFontSize(cfg.editorFontSize);
      this.applySplitRatio(cfg.editorSplitRatio);
      this.applyZoom(cfg.previewZoom);
      applyTheme(cfg.theme, cfg.uiFontScale);
      const themeBtn = this.statusRight.querySelector<HTMLButtonElement>('button[title="切换主题"], button[title="Switch Theme"]');
      if (themeBtn) themeBtn.textContent = isEffectiveDark(cfg.theme) ? '☀' : '☾';
      this.renderStatus();
    });
    // 缩放滑块拖动中的轻量事件：仅应用缩放，不触发状态栏重建
    window.addEventListener('rustmd:preview-zoom', (e) => {
      const val = (e as CustomEvent<number>).detail;
      if (typeof val === 'number' && Number.isFinite(val)) {
        this.applyZoom(Math.max(0.5, Math.min(2, val)));
      }
    });
  }

  destroy() {
    this.unlistenExternal?.();
    this.tabResizeObserver?.disconnect();
    this.sync.detach();
    this.editor?.destroy();
    this.pdfViewer?.destroy();
  }
}
