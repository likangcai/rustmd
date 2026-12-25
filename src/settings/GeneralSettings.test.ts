import { beforeEach, describe, expect, it } from 'vitest';
import { GeneralSettings } from './GeneralSettings';
import type { AppHost } from '../host';
import type { AppConfig, AppView, RecentFile } from '../types';
import { Router } from '../router';

const BASE: AppConfig = {
  language: 'zhCn',
  theme: 'light',
  uiFontScale: 'normal',
  defaultWorkMode: 'split',
  showTocOnStartup: true,
  editorSyntaxHighlight: true,
  previewRefreshMode: 'debounce',
  previewDebounceMs: 800,
  editorFontSize: 14,
  previewZoom: 1,
  editorSplitRatio: 0.5,
  defaultExportDir: null,
  largeDocThresholdKb: 500,
  defaultPdfEngine: 'webView',
  defaultWordMode: 'basic',
  defaultTypstFormat: 'pdf',
  pluginUpdateChannel: 'stable',
  pluginMirror: null,
  autoCheckPluginUpdates: true,
  assocSelected: [],
  assocCustom: [],
};

function makeHost(config: AppConfig): AppHost {
  return {
    config,
    router: new Router(),
    tabs: [],
    activeTabId: null,
    activeTab: null,
    async openPath() {},
    newTab() {},
    async closeTab() {},
    async saveTab() { return true; },
    async updateConfig(patch) { Object.assign(config, patch); },
    async refreshRecent() {},
    showSettings() {},
    navigate(_view: AppView) {},
    async getRecentFiles(): Promise<RecentFile[]> { return []; },
    onTabChanged() {},
    renderNav() {},
  };
}

describe('GeneralSettings 选中状态渲染', () => {
  beforeEach(() => {
    document.body.replaceChildren();
  });

  it('segmented 高亮与配置一致（浅色主题）', () => {
    const host = makeHost({ ...BASE, theme: 'light' });
    const settings = new GeneralSettings(host);
    const buttons = Array.from(settings.element.querySelectorAll('.segmented button'));
    const appearance = buttons.filter((b) => ['浅色', '深色', '跟随系统'].includes(b.textContent ?? ''));
    const active = appearance.find((b) => b.classList.contains('active'));
    expect(active?.textContent).toBe('浅色');
  });

  it('主题切换为深色后重新渲染，高亮跟随配置（回归：选中状态不变化的反馈）', () => {
    const config: AppConfig = { ...BASE, theme: 'light' };
    const host = makeHost(config);
    const settings = new GeneralSettings(host);
    // 模拟点击「深色」→ updateConfig 更新 host.config → 触发重新渲染
    const darkBtn = Array.from(settings.element.querySelectorAll('.segmented button'))
      .find((b) => b.textContent === '深色');
    darkBtn!.dispatchEvent(new Event('click'));
    settings.render();
    const active = Array.from(settings.element.querySelectorAll('.segmented button'))
      .find((b) => b.classList.contains('active') && ['浅色', '深色', '跟随系统'].includes(b.textContent ?? ''));
    expect(active?.textContent).toBe('深色');
  });

  it('跟随系统模式下高亮为「跟随系统」', () => {
    const host = makeHost({ ...BASE, theme: 'system' });
    const settings = new GeneralSettings(host);
    const active = Array.from(settings.element.querySelectorAll('.segmented button'))
      .find((b) => b.classList.contains('active') && ['浅色', '深色', '跟随系统'].includes(b.textContent ?? ''));
    expect(active?.textContent).toBe('跟随系统');
  });
});
