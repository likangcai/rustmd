import { api } from '../api';
import { h } from '../ui';
import workerUrl from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url';

interface PdfPageProxy {
  getViewport: (opts: { scale: number }) => { width: number; height: number };
  render: (opts: { canvasContext: CanvasRenderingContext2D; viewport: unknown }) => { promise: Promise<void> };
}

interface PdfDocumentProxy {
  numPages: number;
  getPage: (n: number) => Promise<PdfPageProxy>;
}

export class PdfViewer {
  private doc: PdfDocumentProxy | null = null;
  private page = 1;
  private scale = 1;
  private renderGen = 0;
  private loadGen = 0;
  private resizeTimer = 0;
  private pageInfo: HTMLElement;
  private canvasHost: HTMLElement;

  constructor(private readonly host: HTMLElement) {
    const bar = h('div', { class: 'pdf-bar' });
    const prev = h('button', { class: 'btn sm', text: '◀', onclick: () => this.go(this.page - 1) });
    const next = h('button', { class: 'btn sm', text: '▶', onclick: () => this.go(this.page + 1) });
    this.pageInfo = h('span', { class: 'muted', text: '—' });
    const zoomOut = h('button', { class: 'btn sm', text: '−', onclick: () => this.setScale(this.scale - 0.2) });
    const zoomIn = h('button', { class: 'btn sm', text: '+', onclick: () => this.setScale(this.scale + 0.2) });
    bar.append(prev, next, this.pageInfo, h('div', { class: 'spacer' }), zoomOut, zoomIn);
    this.canvasHost = h('div', { class: 'pdf-viewer' });
    this.host.replaceChildren(bar, this.canvasHost);
    window.addEventListener('resize', this.onResize);
  }

  /** 窗口尺寸变化后按容器宽度重新适配（防抖 150ms）。 */
  private onResize = () => {
    window.clearTimeout(this.resizeTimer);
    this.resizeTimer = window.setTimeout(() => void this.render(), 150);
  };

  async load(path: string) {
    const gen = ++this.loadGen;
    try {
      const dataUri = await api.readFileBase64(path, 'application/pdf');
      if (gen !== this.loadGen) return;
      const base64 = dataUri.split(',')[1];
      const binary = atob(base64);
      const bytes = new Uint8Array(binary.length);
      for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
      // 使用 legacy 构建：内置 core-js polyfill，兼容较旧的 WebView2 运行时
      // （新式构建依赖 Map.prototype.getOrInsertComputed，旧内核会报 not a function）
      const pdfjs = await import('pdfjs-dist/legacy/build/pdf.mjs');
      pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;
      const doc = (await pdfjs.getDocument({ data: bytes }).promise) as unknown as PdfDocumentProxy;
      if (gen !== this.loadGen) return;
      this.doc = doc;
      this.page = 1;
      await this.render();
    } catch (e) {
      if (gen !== this.loadGen) return;
      this.canvasHost.replaceChildren(
        h('div', { class: 'empty-state', text: `PDF 加载失败: ${e instanceof Error ? e.message : String(e)}` }),
      );
    }
  }

  private async render() {
    if (!this.doc) return;
    const gen = ++this.renderGen;
    try {
      const page = await this.doc.getPage(this.page);
      // 自适应容器宽度：以 scale 1.0 时的页宽为基准，按可用宽度计算缩放，用户缩放作为乘数
      const base = page.getViewport({ scale: 1 });
      const available = (this.canvasHost.parentElement ?? this.canvasHost).clientWidth - 40;
      const fit = Math.max(0.2, Math.min(3, (available > 0 ? available : 800) / base.width));
      const viewport = page.getViewport({ scale: fit * this.scale });
      const canvas = h('canvas');
      canvas.width = viewport.width;
      canvas.height = viewport.height;
      const ctx = canvas.getContext('2d');
      if (ctx) {
        await page.render({ canvasContext: ctx, viewport }).promise;
      }
      if (gen !== this.renderGen) return;
      this.canvasHost.replaceChildren(canvas);
      this.pageInfo.textContent = `${this.page} / ${this.doc.numPages}`;
    } catch (e) {
      if (gen !== this.renderGen) return;
      this.canvasHost.replaceChildren(
        h('div', { class: 'empty-state', text: `PDF 渲染失败: ${e instanceof Error ? e.message : String(e)}` }),
      );
    }
  }

  private async go(page: number) {
    if (!this.doc) return;
    const next = Math.max(1, Math.min(page, this.doc.numPages));
    if (next === this.page) return;
    this.page = next;
    await this.render();
    this.canvasHost.scrollTop = 0;
  }

  private async setScale(scale: number) {
    this.scale = Math.max(0.5, Math.min(3, scale));
    await this.render();
  }

  destroy() {
    window.removeEventListener('resize', this.onResize);
    window.clearTimeout(this.resizeTimer);
    this.doc = null;
    this.host.replaceChildren();
  }
}
