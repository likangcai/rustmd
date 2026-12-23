import DOMPurify from 'dompurify';
import { api } from '../api';
import type { FrontmatterEntry } from '../types';
import { h } from '../ui';
import { enhanceEmoji, enhanceMath, enhanceMermaid, enhanceWikiLinks } from './plugins';

export interface RenderOptions {
  baseDir?: string | null;
  showGutter?: boolean;
  onJumpToLine?: (line: number) => void;
}

export class PreviewRenderer {
  private renderSeq = 0;

  constructor(private readonly host: HTMLElement) {}

  async mount(html: string, frontmatter: FrontmatterEntry[], options: RenderOptions = {}) {
    const seq = ++this.renderSeq;
    const safe = DOMPurify.sanitize(html, {
      ADD_ATTR: ['data-source-line', 'data-end-line', 'data-line', 'target', 'rel', 'id', 'checked', 'disabled', 'type'],
      ADD_TAGS: ['input', 'details', 'summary'],
      FORBID_TAGS: ['script', 'style', 'iframe', 'object', 'embed', 'form'],
    });
    const frag = document.createDocumentFragment();
    const wrapper = h('div', { class: 'md-preview' });
    wrapper.innerHTML = safe;
    frag.append(wrapper);

    if (frontmatter.length > 0) {
      const fm = h('div', { class: 'md-frontmatter' });
      const table = h('table');
      for (const item of frontmatter) {
        table.append(
          h('tr', {}, h('td', { class: 'fm-key', text: item.key }), h('td', { text: item.value })),
        );
      }
      fm.append(table);
      frag.prepend(fm);
    }
    this.host.replaceChildren(frag);

    if (options.showGutter) {
      this.injectGutter(options.onJumpToLine);
    }
    await this.resolveImages(options.baseDir);
    if (seq !== this.renderSeq) return;
    await Promise.all([
      enhanceMath(this.host),
      enhanceMermaid(this.host),
      enhanceEmoji(this.host),
      enhanceWikiLinks(this.host),
    ]);
  }

  private injectGutter(onJump?: (line: number) => void) {
    for (const block of this.host.querySelectorAll<HTMLElement>('.md-block')) {
      const line = Number(block.dataset.sourceLine ?? '0');
      if (!line) continue;
      const gutter = h('span', {
        class: 'md-gutter-line',
        text: String(line),
        title: `跳转到第 ${line} 行`,
        'data-line': String(line),
        onclick: (e: MouseEvent) => {
          e.stopPropagation();
          onJump?.(line);
        },
      });
      const first = block.firstElementChild;
      if (first && first.tagName !== 'SPAN') {
        first.prepend(gutter);
      } else {
        block.prepend(gutter);
      }
    }
  }

  private async resolveImages(baseDir?: string | null) {
    const imgs = Array.from(this.host.querySelectorAll<HTMLImageElement>('img[src]'));
    for (const img of imgs) {
      const src = img.getAttribute('src') ?? '';
      if (src.startsWith('data:') || src.startsWith('http://') || src.startsWith('https://')) continue;
      if (!baseDir) continue;
      try {
        const clean = decodeURIComponent(src.split('?')[0].split('#')[0]).replace(/^(\.\/|\.\.\/)+/, '');
        const full = baseDir.replace(/[\\/]+$/, '') + (baseDir.includes('\\') ? '\\' : '/') + clean.replace(/\//g, baseDir.includes('\\') ? '\\' : '/');
        const uri = await api.readFileBase64(full);
        img.src = uri;
      } catch {
        img.title = `无法加载本地图片: ${src}`;
      }
    }
  }

  getCleanHtml(): string {
    const clone = this.host.cloneNode(true) as HTMLElement;
    clone.querySelectorAll('.md-gutter-line, .md-frontmatter, .mermaid-error').forEach((n) => n.remove());
    return clone.innerHTML;
  }

  findAnchorByLine(line: number): HTMLElement | null {
    const blocks = Array.from(this.host.querySelectorAll<HTMLElement>('.md-block'));
    let best: HTMLElement | null = null;
    let bestDiff = Infinity;
    for (const block of blocks) {
      const start = Number(block.dataset.sourceLine ?? 0);
      const diff = Math.abs(start - line);
      if (start <= line && diff < bestDiff) {
        best = block;
        bestDiff = diff;
      }
    }
    return best ?? blocks[0] ?? null;
  }

  flashBlock(htmlId: string) {
    const el = document.getElementById(htmlId);
    if (!el) return;
    el.classList.remove('md-flash');
    void el.offsetWidth;
    el.classList.add('md-flash');
    setTimeout(() => el.classList.remove('md-flash'), 1100);
  }
}
