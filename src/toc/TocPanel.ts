import type { TocItem } from '../types';
import { h } from '../ui';

export class TocPanel {
  readonly element: HTMLElement;
  private items: TocItem[] = [];
  private activeAnchor = '';
  private buttons = new Map<string, HTMLButtonElement>();

  constructor(private onSelect: (item: TocItem) => void) {
    this.element = h('div', { class: 'sidebar-content' });
  }

  setItems(items: TocItem[]) {
    this.items = items;
    this.buttons.clear();
    this.element.replaceChildren();
    if (items.length === 0) {
      this.element.append(h('div', { class: 'empty-state', text: '暂无目录' }));
      return;
    }
    for (const item of items) {
      const btn = h('button', {
        class: 'toc-item',
        style: `padding-left: ${12 + (item.level - 1) * 12}px`,
        text: item.text,
        title: `第 ${item.sourceLine} 行`,
        onclick: () => this.onSelect(item),
      });
      this.buttons.set(item.anchorId, btn);
      this.element.append(btn);
    }
    if (this.activeAnchor) this.setActive(this.activeAnchor);
  }

  setActive(anchorId: string) {
    if (this.activeAnchor === anchorId) return;
    this.activeAnchor = anchorId;
    for (const [id, btn] of this.buttons) {
      btn.classList.toggle('active', id === anchorId);
    }
    const active = this.buttons.get(anchorId);
    active?.scrollIntoView({ block: 'nearest' });
  }

  /** ScrollSpy: highlight the heading closest above the current preview scroll Y. */
  scrollSpy(previewEl: HTMLElement) {
    let active = '';
    for (const item of this.items) {
      const el = document.getElementById(item.anchorId);
      if (!el) continue;
      const rel = el.getBoundingClientRect().top - previewEl.getBoundingClientRect().top;
      if (rel <= 96) active = item.anchorId;
    }
    if (active) this.setActive(active);
  }
}
