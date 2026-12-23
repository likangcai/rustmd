import { api } from '../api';
import type { DirEntry } from '../types';
import { h } from '../ui';

const iconFor = (entry: DirEntry) =>
  entry.isDir ? '📁' : ['md', 'markdown', 'mdown', 'mkd'].includes(entry.ext) ? '📄' : '📎';

export class FileTree {
  readonly element: HTMLElement;
  private expanded = new Set<string>();
  private rootPath = '';

  constructor(private onOpenFile: (path: string) => void) {
    this.element = h('div', { class: 'sidebar-content' });
  }

  async load(rootPath: string) {
    this.rootPath = rootPath;
    this.expanded.clear();
    await this.render();
  }

  private async render() {
    this.element.replaceChildren();
    if (!this.rootPath) return;
    await this.renderLevel(this.rootPath, 0);
  }

  private async renderLevel(dir: string, depth: number) {
    try {
      const entries = await api.listDir(dir);
      for (const entry of entries) {
        const row = h('button', {
          class: 'tree-item',
          style: `padding-left: ${10 + depth * 14}px`,
          onclick: async () => {
            if (entry.isDir) {
              if (this.expanded.has(entry.path)) this.expanded.delete(entry.path);
              else this.expanded.add(entry.path);
              await this.render();
            } else {
              this.onOpenFile(entry.path);
            }
          },
        });
        row.append(
          h('span', { class: 'tree-icon', text: iconFor(entry) }),
          h('span', { class: 'tree-name', text: entry.name }),
        );
        this.element.append(row);
        if (entry.isDir && this.expanded.has(entry.path)) {
          await this.renderLevel(entry.path, depth + 1);
        }
      }
    } catch (e) {
      this.element.append(h('div', { class: 'empty-state', text: `读取目录失败: ${String(e)}` }));
    }
  }
}
