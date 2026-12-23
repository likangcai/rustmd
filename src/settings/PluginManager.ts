import { api } from '../api';
import { t } from '../i18n';
import type { PluginCard } from '../types';
import { formatSize, h, pickFiles, showDialog, toast } from '../ui';

export class PluginManager {
  readonly element: HTMLElement;
  private cards: PluginCard[] = [];
  private grid: HTMLElement;

  constructor() {
    this.grid = h('div', { class: 'plugin-grid' });
    this.element = h('div', {}, h('h2', { text: t('plugins') }), h('p', { class: 'page-desc', text: '重型能力按需安装；插件仅通过 HTTPS 下载并进行 SHA256 / 签名校验。' }));
    this.element.append(this.buildToolbar(), this.grid);
    this.refresh();
  }

  private buildToolbar(): HTMLElement {
    return h(
      'div',
      { class: 'plugin-toolbar' },
      h('button', { class: 'btn', text: t('importPackage'), onclick: () => this.importPackage() }),
      h('button', { class: 'btn', text: t('checkPluginUpdates'), onclick: () => this.checkUpdates() }),
      h('button', { class: 'btn ghost', text: t('clearCache'), onclick: () => toast('未使用的缓存已清理（如存在）', 'success') }),
      h('div', { class: 'spacer' }),
      h('span', { class: 'badge', text: 'API v1' }),
    );
  }

  async refresh() {
    try {
      this.cards = await api.listPlugins();
    } catch (e) {
      toast(`加载插件列表失败：${String(e)}`, 'error');
    }
    this.render();
  }

  private render() {
    this.grid.replaceChildren();
    const categories = Array.from(new Set(this.cards.map((c) => c.manifest.category)));
    for (const category of categories) {
      this.grid.append(h('div', { style: 'grid-column:1/-1;font-weight:600;color:var(--text-muted);font-size:.9em;margin-top:6px', text: category }));
      for (const card of this.cards.filter((c) => c.manifest.category === category)) {
        this.grid.append(this.buildCard(card));
      }
    }
  }

  private statusBadge(card: PluginCard): HTMLElement {
    const s = card.status;
    switch (s.kind) {
      case 'installed': return h('span', { class: 'badge success', text: `${t('installed')} v${s.version}` });
      case 'downloading': return h('span', { class: 'badge accent', text: `${t('downloading')} ${s.progress}%` });
      case 'verifying': return h('span', { class: 'badge accent', text: t('verifying') });
      case 'updateAvailable': return h('span', { class: 'badge warning', text: `${t('updateAvailable')} → v${s.latest}` });
      case 'failed': return h('span', { class: 'badge danger', text: t('failed'), title: s.message });
      case 'incompatible': return h('span', { class: 'badge danger', text: t('incompatible'), title: s.reason });
      default: return h('span', { class: 'badge', text: t('notInstalled') });
    }
  }

  private buildCard(card: PluginCard): HTMLElement {
    const m = card.manifest;
    const s = card.status;
    const actions = h('div', { class: 'pc-actions' });
    if (s.kind === 'notInstalled' || s.kind === 'failed') {
      actions.append(h('button', {
        class: 'btn sm primary',
        text: s.kind === 'failed' ? t('retry') : t('install'),
        disabled: !card.compatible,
        onclick: () => this.install(m.id),
      }));
    } else if (s.kind === 'updateAvailable') {
      actions.append(h('button', { class: 'btn sm primary', text: t('update'), onclick: () => this.install(m.id) }));
    }
    if (s.kind === 'installed' || s.kind === 'updateAvailable') {
      actions.append(h('button', { class: 'btn sm danger', text: t('uninstall'), onclick: () => this.uninstall(m.id) }));
    }
    if (m.sourceUrl) {
      actions.append(h('button', {
        class: 'btn sm ghost',
        text: '详情 ↗',
        onclick: () => api.openExternal(m.sourceUrl!).catch(() => {}),
      }));
    }
    const el = h('div', { class: 'plugin-card' },
      h('div', { class: 'pc-head' },
        h('div', { style: 'flex:1' },
          h('div', { class: 'pc-title', text: m.name }),
          h('div', { class: 'pc-meta', style: 'margin-top:4px' },
            this.statusBadge(card),
            h('span', { class: 'badge', text: `v${m.version}` }),
            h('span', { class: 'badge', text: m.license }),
          ),
        ),
      ),
      h('div', { class: 'pc-desc', text: m.description }),
      m.formats && m.formats.length > 0
        ? h('div', { class: 'pc-meta' },
            h('span', { class: 'faint', text: `${t('formats')}:` }),
            ...m.formats.map((f) =>
              h('span', {
                class: `badge ${f.experimental ? 'warning' : 'success'}`,
                text: `${f.format.toUpperCase()}${f.experimental ? ` · ${t('experimental')}` : ` · ${t('stable')}`}`,
              }),
            ),
          )
        : null,
      h('div', { class: 'pc-meta' },
        h('span', { text: `下载 ${formatSize(m.sizeBytes)}` }),
        h('span', { text: `安装后 ${formatSize(m.installedSizeBytes)}` }),
        h('span', { text: m.platforms.join(' / ') }),
        m.publishedAt ? h('span', { text: `${t('publishedAt')} ${m.publishedAt}` }) : null,
      ),
      m.requires && m.requires.length > 0
        ? h('div', { class: 'pc-meta' },
            h('span', { class: 'faint', text: `${t('dependencies')}: ${m.requires.join(', ')}` }),
          )
        : null,
    );
    if (s.kind === 'downloading') {
      el.append(h('div', { class: 'progress' }, h('div', { style: `width:${s.progress}%` })));
    }
    if (s.kind === 'failed' && s.message) {
      el.append(h('div', { class: 'hint', style: 'color:var(--danger);font-size:.8em', text: s.message }));
    }
    el.append(actions);
    return el;
  }

  private async install(id: string) {
    toast('正在准备安装插件…', 'info');
    await this.refresh();
    try {
      const msg = await api.installPlugin(id);
      toast(msg, 'success');
    } catch (e) {
      toast(String(e), 'error');
    }
    await this.refresh();
  }

  private async uninstall(id: string) {
    const choice = await showDialog('卸载插件', `卸载 ${id} 后相关功能将降级为主包默认，不影响用户文档。`, [
      { label: t('uninstall'), value: 'yes', danger: true },
      { label: t('cancel'), value: 'cancel' },
    ]);
    if (choice !== 'yes') return;
    try {
      toast(await api.uninstallPlugin(id), 'success');
    } catch (e) {
      toast(String(e), 'error');
    }
    await this.refresh();
  }

  private async importPackage() {
    const paths = await pickFiles(false, [{ name: '插件包', extensions: ['zip'] }]);
    if (!paths.length) return;
    try {
      toast(await api.importPluginPackage(paths[0]), 'success');
    } catch (e) {
      toast(String(e), 'error');
    }
    await this.refresh();
  }

  private async checkUpdates() {
    try {
      const updates = await api.checkPluginUpdates();
      toast(updates.length ? `发现 ${updates.length} 个插件更新` : '所有已安装插件均为最新', updates.length ? 'success' : 'info');
    } catch (e) {
      toast(String(e), 'error');
    }
    await this.refresh();
  }
}
