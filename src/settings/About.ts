import { api } from '../api';
import { t } from '../i18n';
import { h, toast } from '../ui';

export class About {
  readonly element: HTMLElement;

  constructor() {
    this.element = h('div', { style: 'width:100%;max-width:860px;margin:0 auto' },
      h('h2', { text: `${t('appName')} · ${t('about')}` }),
      h('p', { class: 'page-desc', text: t('aboutDesc') }),
      h('div', { class: 'setting-row' },
        h('div', { class: 'label', text: t('version') }),
        h('span', { class: 'badge accent', text: __APP_VERSION__ }),
      ),
      h('div', { class: 'setting-row' },
        h('div', { class: 'label', text: '技术底座' }),
        h('span', { class: 'muted', text: 'Rust + Tauri 2 + WebView + CodeMirror 6' }),
      ),
      h('div', { class: 'setting-row' },
        h('div', { class: 'label', text: t('license') }),
        h('span', { class: 'muted', text: 'MIT' }),
      ),
      h('div', { class: 'setting-row' },
        h('div', { class: 'label', text: '隐私' }),
        h('span', { class: 'muted', text: '纯本地运行；除检查更新、官网与插件下载外不联网' }),
      ),
      h('div', { style: 'display:flex;gap:8px;margin-top:20px' },
        h('button', {
          class: 'btn primary',
          text: t('checkUpdate'),
          onclick: async () => {
            const info = await api.checkUpdate();
            toast(`${info.message}（当前 ${info.currentVersion}）`, info.available ? 'success' : 'info');
          },
        }),
        h('button', { class: 'btn', text: t('website'), onclick: () => api.openExternal('https://github.com/likangcai/rustmd').catch(() => {}) }),
        h('button', { class: 'btn', text: t('privacy'), onclick: () => toast('纯本地运行，不收集任何用户数据', 'info') }),
      ),
    );
  }
}
