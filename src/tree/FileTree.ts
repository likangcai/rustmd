import { api } from '../api';
import type { DirEntry } from '../types';
import { h } from '../ui';

const iconFor = (entry: DirEntry) =>
  entry.isDir ? '📁' : ['md', 'markdown', 'mdown', 'mkd'].includes(entry.ext) ? '📄' : '📎';

export class FileTree {
  readonly element: HTMLElement;
  private expanded = new Set<string>();
  private rootPath = '';
  private parentPath: string | null = null;
  /** 渲染代数：每次 render 递增；异步渲染过程中若代数已过期则放弃，防止并发渲染交错追加出重复条目 */
  private renderGen = 0;
  private loadGen = 0;

  constructor(
    private onOpenFile: (path: string) => void,
    private onNavigate?: (dir: string) => void,
  ) {
    this.element = h('div', { class: 'sidebar-content' });
  }

  async load(rootPath: string) {
    const gen = ++this.loadGen;
    const parent = await this.resolveParent(rootPath);
    if (gen !== this.loadGen) return;
    this.rootPath = rootPath;
    this.parentPath = parent;
    this.expanded.clear();
    await this.render();
  }

  /** 返回上一级目录；已在根盘符时无操作。 */
  async goUp() {
    if (!this.parentPath) return;
    const parent = this.parentPath;
    await this.load(parent);
    this.onNavigate?.(parent);
  }

  hasParent(): boolean {
    return this.parentPath !== null;
  }

  private async resolveParent(rootPath: string): Promise<string | null> {
    if (!rootPath) return null;
    try {
      const info = await api.pathInfo(rootPath);
      if (!info.exists) return null;
      const sep = Math.max(rootPath.lastIndexOf('/'), rootPath.lastIndexOf('\\'));
      // 盘符根（如 C:\）没有上一级
      return sep > 0 && sep < rootPath.length - 1 ? rootPath.slice(0, sep) : null;
    } catch {
      return null;
    }
  }

  private async render() {
    const gen = ++this.renderGen;
    this.element.replaceChildren();
    if (!this.rootPath) return;
    if (this.hasParent()) {
      const upBtn = h('button', {
        class: 'tree-item tree-up',
        title: '返回上一级',
        onclick: () => void this.goUp(),
      });
      upBtn.append(
        h('span', { class: 'tree-icon', text: '↩' }),
        h('span', { class: 'tree-name muted', text: '返回上一级' }),
      );
      this.element.append(upBtn);
    }
    await this.renderLevel(this.rootPath, 0, gen);
  }

  private async renderLevel(dir: string, depth: number, gen: number) {
    try {
      const entries = await api.listDir(dir);
      if (gen !== this.renderGen) return; // 已被更新的渲染取代，放弃本次结果
      for (const entry of entries) {
        if (gen !== this.renderGen) return;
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
          await this.renderLevel(entry.path, depth + 1, gen);
          if (gen !== this.renderGen) return;
        }
      }
    } catch (e) {
      if (gen === this.renderGen) {
        this.element.append(h('div', { class: 'empty-state', text: `读取目录失败: ${String(e)}` }));
      }
    }
  }
}
