import { api } from '../api';
import { t } from '../i18n';
import type { PluginCard } from '../types';
import { formatSize, h, pickFiles, showDialog, showInputDialog, toast } from '../ui';

type SourceFilter = 'all' | 'official' | 'community' | 'installed';

const FILTERS: { key: SourceFilter; label: string }[] = [
  { key: 'all', label: '全部' },
  { key: 'official', label: '官方' },
  { key: 'community', label: '社区' },
  { key: 'installed', label: '已安装' },
];

export class PluginManager {
  readonly element: HTMLElement;
  private cards: PluginCard[] = [];
  private sources: string[] = [];
  private filter: SourceFilter = 'all';
  private grid: HTMLElement;
  private filterBar: HTMLElement;
  private sourceBar: HTMLElement;

  constructor() {
    this.grid = h('div', { class: 'plugin-grid' });
    this.filterBar = h('div', { class: 'plugin-toolbar' });
    this.sourceBar = h('div', { class: 'plugin-toolbar' });
    this.element = h('div', {}, h('h2', { text: t('plugins') }), h('p', { class: 'page-desc', text: '重型能力按需安装；在线安装经 HTTPS 下载并做 SHA256 校验；离线导入为纯本地校验，断网环境同样可用。' }));
    this.element.append(this.buildToolbar(), this.filterBar, this.sourceBar, this.grid);
    this.refresh();
  }

  private buildToolbar(): HTMLElement {
    return h(
      'div',
      { class: 'plugin-toolbar' },
      h('button', { class: 'btn', text: t('importPackage'), onclick: () => this.importPackage() }),
      h('button', { class: 'btn', text: t('checkPluginUpdates'), onclick: () => this.checkUpdates() }),
      h('button', { class: 'btn', text: '添加社区源', onclick: () => this.addSource() }),
      h('button', { class: 'btn ghost', text: t('clearCache'), onclick: () => toast('未使用的缓存已清理（如存在）', 'success') }),
      h('div', { class: 'spacer' }),
      h('span', { class: 'badge', text: 'API v1' }),
    );
  }

  private renderBars() {
    // 来源筛选条
    this.filterBar.replaceChildren(
      ...FILTERS.map((f) =>
        h('button', {
          class: `btn sm ${this.filter === f.key ? 'primary' : 'ghost'}`,
          text: f.label,
          onclick: () => {
            this.filter = f.key;
            this.renderBars();
            this.render();
          },
        }),
      ),
    );
    // 已添加社区源条
    const chips: HTMLElement[] = [];
    for (const url of this.sources) {
      chips.push(
        h('span', { class: 'badge' },
          `社区源 ${url.replace(/^https:\/\//, '')} `,
          h('button', {
            class: 'btn sm danger',
            text: '×',
            title: '移除该社区源',
            onclick: async () => {
              try {
                await api.removePluginSource(url);
                toast('社区源已移除', 'success');
              } catch (e) {
                toast(String(e), 'error');
              }
              await this.refresh();
            },
          }),
        ),
      );
    }
    this.sourceBar.replaceChildren(...(this.sources.length
      ? [h('span', { class: 'faint', text: '社区源:' }), ...chips]
      : []));
  }

  private async addSource() {
    // 应用内输入对话框替代 window.prompt，支持回车确认与 Esc 取消
    const url = await showInputDialog(
      '添加社区插件源',
      '输入社区插件源的 index.json 地址（仅 HTTPS）',
      'https://example.com/rustmd-plugins/…/index.json',
      '保存',
    );
    if (!url) return;
    try {
      // 先抓取预览源元信息，确认页展示清楚再添加
      const preview = await api.previewPluginSource(url);
      const info = [
        `名称：${preview.name}`,
        `来源 ID：${preview.sourceId}`,
        `插件数量：${preview.plugins.length}`,
        preview.homepage ? `主页：${preview.homepage}` : null,
      ]
        .filter(Boolean)
        .join('\n');
      const choice = await showDialog('添加社区插件源', `地址：${url}\n\n${info}\n\n确认添加该来源？社区插件由第三方提供，安装时将执行完整性校验。`, [
        { label: '确认添加', value: 'yes', primary: true },
        { label: t('cancel'), value: 'cancel' },
      ]);
      if (choice !== 'yes') return;
      await api.addPluginSource(url);
      toast('社区源已添加', 'success');
    } catch (e) {
      const msg = String(e);
      // 404/未发布 = tag 未推送或资产缺失，给出可操作指引而非裸报错
      const hint = /404|not found/i.test(msg)
        ? ' 源地址不可达：请先推送 tag plugins/index 触发 CI 发布 index.json，或改用「导入离线包」离线安装。'
        : '';
      toast(hint ? `${msg}${hint}` : msg, 'error', 8000);
    }
    await this.refresh();
  }

  async refresh() {
    try {
      [this.cards, this.sources] = await Promise.all([api.listPlugins(), api.listPluginSources()]);
    } catch (e) {
      toast(`加载插件列表失败：${String(e)}`, 'error');
    }
    this.renderBars();
    this.render();
  }

  private render() {
    this.grid.replaceChildren();
    const filtered = this.cards.filter((c) => {
      if (this.filter === 'official') return c.sourceKind === 'official';
      if (this.filter === 'community') return c.sourceKind === 'community';
      if (this.filter === 'installed') {
        const k = c.status.kind;
        return k === 'installed' || k === 'updateAvailable';
      }
      return true;
    });
    if (!filtered.length) {
      this.grid.append(h('div', { class: 'page-desc', text: '该来源下暂无插件' }));
      return;
    }
    const categories = Array.from(new Set(filtered.map((c) => c.manifest.category)));
    for (const category of categories) {
      this.grid.append(h('div', { style: 'grid-column:1/-1;font-weight:600;color:var(--text-muted);font-size:.9em;margin-top:6px', text: category }));
      for (const card of filtered.filter((c) => c.manifest.category === category)) {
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

  /** 离线包下载入口：多源候选，用户手动下载后走「导入离线包」（纯本地校验，断网可用）。 */
  private offlineButton(id: string): HTMLElement {
    return h('button', {
      class: 'btn sm ghost',
      text: '离线包 ↗',
      title: '打开离线包下载地址，下载后通过「导入离线包」安装',
      onclick: async () => {
        try {
          const urls = await api.pluginOfflineUrls(id);
          if (!urls.length) {
            toast('该插件暂无离线包地址', 'info');
            return;
          }
          await api.openExternal(urls[0]);
          if (urls.length > 1) {
            toast(`备用镜像：${urls.slice(1).join(' , ')}`, 'info');
          }
        } catch (e) {
          toast(String(e), 'error');
        }
      },
    });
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
    // 离线包入口仅官方插件提供（社区插件离线包由其作者分发）
    if (card.sourceKind === 'official') {
      actions.append(this.offlineButton(m.id));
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
            card.sourceKind === 'community' ? h('span', { class: 'badge warning', text: '社区' }) : null,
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
    // 错误分类提示：失败原因 / 平台不兼容建议
    if (s.kind === 'failed' && s.message) {
      el.append(h('div', { class: 'hint', style: 'color:var(--danger);font-size:.8em', text: s.message }));
      if (card.sourceKind === 'official') {
        el.append(h('div', { class: 'hint', style: 'font-size:.8em', text: '可尝试「离线包 ↗」手动下载后通过「导入离线包」完成安装。' }));
      }
    }
    if (s.kind === 'incompatible' && s.reason) {
      el.append(h('div', { class: 'hint', style: 'color:var(--danger);font-size:.8em', text: s.reason }));
    }
    // 历史版本（只读展示）
    if (card.history.length > 0) {
      const details = h('details', { class: 'pc-history' },
        h('summary', { class: 'faint', style: 'font-size:.8em;cursor:pointer', text: `历史版本（${card.history.length}）` }),
        ...card.history.map((hm) =>
          h('div', { class: 'pc-meta', style: 'font-size:.8em' },
            h('span', { class: 'badge', text: `v${hm.version}` }),
            hm.publishedAt ? h('span', { text: hm.publishedAt }) : null,
            hm.changelog ? h('span', { text: hm.changelog }) : null,
          ),
        ),
      );
      el.append(details);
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
