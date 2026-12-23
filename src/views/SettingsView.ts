import { t } from '../i18n';
import { About } from '../settings/About';
import { GeneralSettings } from '../settings/GeneralSettings';
import { PluginManager } from '../settings/PluginManager';
import { Shortcuts } from '../settings/Shortcuts';
import { h } from '../ui';
import type { AppHost } from '../host';

export type SettingsSection = 'general' | 'plugins' | 'shortcuts' | 'about';

export class SettingsView {
  readonly element: HTMLElement;
  private content: HTMLElement;
  private nav: HTMLElement;
  private section: SettingsSection = 'general';
  private general: GeneralSettings | null = null;
  private pluginManager: PluginManager | null = null;

  constructor(private host: AppHost) {
    this.nav = h('nav', { class: 'settings-nav' });
    this.content = h('div', { class: 'settings-content' });
    this.element = h('div', { class: 'settings-shell' }, this.nav, this.content);
    // 配置热更新时同步刷新当前页的开关/选项状态
    window.addEventListener('rustmd:config-changed', () => {
      if (this.section === 'general' && this.general) {
        this.general.render();
      }
      if (this.section === 'plugins') this.pluginManager?.refresh();
    });
    this.render();
  }

  show(section: SettingsSection = 'general') {
    this.section = section;
    if (section === 'plugins') this.pluginManager?.refresh();
    this.render();
  }

  render() {
    this.nav.replaceChildren();
    const items: [SettingsSection, string][] = [
      ['general', t('general')],
      ['plugins', t('plugins')],
      ['shortcuts', t('shortcuts')],
      ['about', t('about')],
    ];
    for (const [key, label] of items) {
      this.nav.append(h('button', {
        class: this.section === key ? 'active' : '',
        text: label,
        onclick: () => this.show(key),
      }));
    }
    switch (this.section) {
      case 'general':
        this.general = new GeneralSettings(this.host);
        this.content.replaceChildren(this.general.element);
        break;
      case 'plugins':
        if (!this.pluginManager) this.pluginManager = new PluginManager();
        this.content.replaceChildren(this.pluginManager.element);
        break;
      case 'shortcuts':
        this.content.replaceChildren(new Shortcuts().element);
        break;
      case 'about':
        this.content.replaceChildren(new About().element);
        break;
    }
  }
}
