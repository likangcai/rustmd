import { t } from '../i18n';
import type { AppHost } from '../host';
import type { AssocState } from '../types';
import { api } from '../api';
import { h, pickDirectory, toast } from '../ui';

function row(label: string, hint: string, control: HTMLElement): HTMLElement {
  return h(
    'div',
    { class: 'setting-row' },
    h('div', {}, h('div', { class: 'label', text: label }), hint ? h('div', { class: 'hint', text: hint }) : null),
    h('div', { class: 'control' }, control),
  );
}

export class GeneralSettings {
  readonly element: HTMLElement;

  constructor(private host: AppHost) {
    this.element = h('div');
    this.render();
  }

  render() {
    const cfg = this.host.config;
    this.element.replaceChildren();
    this.element.append(
      h('h2', { text: t('general') }),
      h('p', { class: 'page-desc', text: '所有设置即时生效并自动持久化，无需重启。' }),
    );

    const group = (title: string) => this.element.append(h('div', { class: 'setting-group-title', text: title }));

    group('基础');
    this.element.append(
      row(t('language'), '', h('div', { class: 'segmented' },
        h('button', { class: cfg.language === 'zhCn' ? 'active' : '', text: '简体中文', onclick: () => this.host.updateConfig({ language: 'zhCn' }) }),
        h('button', { class: cfg.language === 'en' ? 'active' : '', text: 'English', onclick: () => this.host.updateConfig({ language: 'en' }) }),
      )),
      row(t('appearance'), '打印时强制浅色', h('div', { class: 'segmented' },
        ...(['light', 'dark', 'system'] as const).map((v) => h('button', {
          class: cfg.theme === v ? 'active' : '',
          text: t(v),
          onclick: () => this.host.updateConfig({ theme: v }),
        })),
      )),
      row(t('uiFontScale'), '独立于编辑器字号与预览缩放', h('div', { style: 'display:flex;flex-direction:column;align-items:flex-end;gap:8px' },
        h('div', { class: 'segmented' },
          ...(['small', 'normal', 'large', 'xlarge', 'xxlarge'] as const).map((v, i) => h('button', {
            class: cfg.uiFontScale === v ? 'active' : '',
            text: ['小', '一般', '大', '中大', '特大'][i],
            onclick: () => this.host.updateConfig({ uiFontScale: v }),
          })),
        ),
        h('div', { class: 'font-scale-demo', style: 'width:280px' },
          h('div', { class: 'demo-title', text: '实时示例 · 标题文本' }),
          h('div', { class: 'demo-body', text: '界面字体大小会同步应用到工具栏、菜单与设置页面。' }),
        ),
      )),
      row(t('defaultWorkMode'), '', h('div', { class: 'segmented' },
        h('button', { class: cfg.defaultWorkMode === 'reading' ? 'active' : '', text: t('readingMode'), onclick: () => this.host.updateConfig({ defaultWorkMode: 'reading' }) }),
        h('button', { class: cfg.defaultWorkMode === 'split' ? 'active' : '', text: t('editMode'), onclick: () => this.host.updateConfig({ defaultWorkMode: 'split' }) }),
      )),
      row(t('showToc'), '', this.switch(cfg.showTocOnStartup, (v) => this.host.updateConfig({ showTocOnStartup: v }))),
      row(t('syntaxHighlight'), '关闭后纯文本显示，保留行号与双向定位', this.switch(cfg.editorSyntaxHighlight, (v) => this.host.updateConfig({ editorSyntaxHighlight: v }))),
    );

    group('预览与编辑');
    this.element.append(
      row(t('previewRefresh'), '', h('div', { class: 'segmented' },
        ...(['debounce', 'realtime', 'manual'] as const).map((v) => h('button', {
          class: cfg.previewRefreshMode === v ? 'active' : '',
          text: t(v),
          onclick: () => this.host.updateConfig({ previewRefreshMode: v }),
        })),
      )),
      row(t('debounceDelay'), '200–3000 ms，仅停笔模式启用', h('input', {
        class: 'input',
        type: 'number',
        min: '200',
        max: '3000',
        step: '100',
        value: String(cfg.previewDebounceMs),
        style: 'width:110px',
        onchange: (e: Event) => this.host.updateConfig({ previewDebounceMs: Number((e.target as HTMLInputElement).value) }),
      })),
      row(t('editorFontSize'), '', h('input', {
        class: 'input',
        type: 'number',
        min: '10',
        max: '32',
        value: String(cfg.editorFontSize),
        style: 'width:80px',
        onchange: (e: Event) => this.host.updateConfig({ editorFontSize: Number((e.target as HTMLInputElement).value) }),
      })),
      row(t('previewZoom'), 'Ctrl + 滚轮 / Ctrl ±', h('input', {
        type: 'range',
        min: '0.5',
        max: '2',
        step: '0.05',
        value: String(cfg.previewZoom),
        oninput: (e: Event) => {
          // 拖动中只发轻量事件实时预览，松手（change）才持久化
          const val = Number((e.target as HTMLInputElement).value);
          window.dispatchEvent(new CustomEvent('rustmd:preview-zoom', { detail: val }));
        },
        onchange: (e: Event) => this.host.updateConfig({ previewZoom: Number((e.target as HTMLInputElement).value) }),
      })),
      row(t('largeDocThreshold'), '超过阈值自动降级为停笔刷新', h('input', {
        class: 'input',
        type: 'number',
        min: '50',
        max: '10000',
        value: String(cfg.largeDocThresholdKb),
        style: 'width:110px',
        onchange: (e: Event) => this.host.updateConfig({ largeDocThresholdKb: Number((e.target as HTMLInputElement).value) }),
      })),
    );

    group('导出与插件');
    this.element.append(
      row(t('defaultExportDir'), cfg.defaultExportDir ?? '默认与源文件同目录', h('div', { style: 'display:flex;gap:6px' },
        h('button', { class: 'btn sm', text: '选择', onclick: async () => {
          const dir = await pickDirectory();
          if (dir) { await this.host.updateConfig({ defaultExportDir: dir }); toast('已设置默认导出目录', 'success'); }
        } }),
        cfg.defaultExportDir ? h('button', { class: 'btn sm ghost', text: '清除', onclick: () => this.host.updateConfig({ defaultExportDir: null }) }) : null,
      )),
      row('默认 PDF 引擎', t('typstMultiFormatHint'), h('div', { class: 'segmented' },
        h('button', { class: cfg.defaultPdfEngine === 'webView' ? 'active' : '', text: 'WebView', onclick: () => this.host.updateConfig({ defaultPdfEngine: 'webView' }) }),
        h('button', { class: cfg.defaultPdfEngine === 'typst' ? 'active' : '', text: 'Typst (插件)', onclick: () => this.host.updateConfig({ defaultPdfEngine: 'typst' }) }),
      )),
      row(t('defaultTypstFormat'), 'PDF / SVG / PNG 稳定；HTML 为实验性高级选项，不在此处默认', h('div', { class: 'segmented' },
        ...(['pdf', 'svg', 'png'] as const).map((v) => h('button', {
          class: cfg.defaultTypstFormat === v ? 'active' : '',
          text: v.toUpperCase(),
          onclick: () => this.host.updateConfig({ defaultTypstFormat: v }),
        })),
      )),
      row('默认 Word 模式', '', h('div', { class: 'segmented' },
        h('button', { class: cfg.defaultWordMode === 'basic' ? 'active' : '', text: '基础', onclick: () => this.host.updateConfig({ defaultWordMode: 'basic' }) }),
        h('button', { class: cfg.defaultWordMode === 'omml' ? 'active' : '', text: 'OMML (插件)', onclick: () => this.host.updateConfig({ defaultWordMode: 'omml' }) }),
      )),
      row('自动检查插件更新', '', this.switch(cfg.autoCheckPluginUpdates, (v) => this.host.updateConfig({ autoCheckPluginUpdates: v }))),
      row('文件关联', '选择双击文件时使用 rustmd 打开的扩展名', h('button', {
        class: 'btn sm',
        text: '配置关联…',
        onclick: () => void this.openAssocDialog(),
      })),
    );
  }

  /** 文件关联对话框：分组复选 + 自定义后缀（参考 mdput）。 */
  private async openAssocDialog() {
    let state: AssocState;
    try {
      state = await api.queryFileAssoc();
    } catch (e) {
      toast(`读取文件关联失败：${String(e)}`, 'error');
      return;
    }
    const selected = new Set(state.selected);
    const custom = new Set(state.custom);

    const backdrop = h('div', { class: 'dialog-backdrop' });
    const close = () => backdrop.remove();
    const countSpan = h('span', { class: 'muted' });
    const updateCount = () => {
      countSpan.textContent = `已选择 ${selected.size + custom.size} 项`;
    };

    const groupsBox = h('div', { class: 'assoc-groups' });
    for (const group of state.groups) {
      const box = h('div', { class: 'assoc-group' });
      box.append(h('div', { class: 'assoc-group-title', text: group.name }));
      for (const item of group.extensions) {
        const checked = selected.has(item.ext);
        const chip = h('button', {
          class: `assoc-chip ${checked ? 'checked' : ''}`,
          text: item.ext,
          title: item.associated ? '当前已关联' : '未关联',
          onclick: () => {
            if (selected.has(item.ext)) selected.delete(item.ext);
            else selected.add(item.ext);
            chip.classList.toggle('checked', selected.has(item.ext));
            updateCount();
          },
        });
        box.append(chip);
      }
      groupsBox.append(box);
    }

    // 自定义后缀
    const customBox = h('div', { class: 'assoc-chips' });
    const renderCustom = () => {
      customBox.replaceChildren();
      for (const ext of custom) {
        customBox.append(
          h('button', {
            class: 'assoc-chip checked',
            text: `${ext} ×`,
            title: '点击移除',
            onclick: () => {
              custom.delete(ext);
              renderCustom();
              updateCount();
            },
          }),
        );
      }
      if (custom.size === 0) customBox.append(h('span', { class: 'muted', text: '暂无自定义后缀' }));
    };
    renderCustom();
    const customInput = h('input', { class: 'input', placeholder: '例如 .mdx、notes（支持多个后缀，空格分隔）', style: 'flex:1' });
    const addCustom = () => {
      for (const raw of (customInput.value as string).split(/[\s,;，；]+/)) {
        const ext = raw.trim().toLowerCase();
        if (!ext) continue;
        const norm = ext.startsWith('.') ? ext : `.${ext}`;
        if (!/^\.[a-z0-9_\-]+$/.test(norm)) {
          toast(`无效后缀：${raw}`, 'error');
          continue;
        }
        custom.add(norm);
      }
      customInput.value = '';
      renderCustom();
      updateCount();
    };

    updateCount();
    const actions = h('div', { class: 'dialog-actions', style: 'width:100%;justify-content:space-between' });
    const applyBtn = h('button', {
      class: 'btn primary',
      text: '应用关联',
      onclick: async () => {
        const list = [...selected];
        const customList = [...custom];
        try {
          await this.host.updateConfig({ assocSelected: list, assocCustom: customList });
          const msg = await api.applyFileAssoc(list, customList);
          toast(msg, 'success');
          close();
        } catch (e) {
          toast(`应用文件关联失败：${String(e)}`, 'error');
        }
      },
    });
    actions.append(
      h('button', { class: 'btn ghost', text: '清空', onclick: () => {
        selected.clear();
        custom.clear();
        for (const chip of groupsBox.querySelectorAll('.assoc-chip.checked')) chip.classList.remove('checked');
        renderCustom();
        updateCount();
      } }),
      countSpan,
      h('div', { style: 'display:flex;gap:8px' },
        h('button', { class: 'btn ghost', text: '关闭', onclick: close }),
        applyBtn,
      ),
    );

    const dialog = h(
      'div',
      { class: 'dialog assoc-dialog' },
      h('h3', { text: '文件关联' }),
      h('p', { class: 'page-desc', text: '选择要使用 rustmd 打开的文件类型。' }),
      groupsBox,
      h('div', { class: 'assoc-group-title', text: '自定义后缀', style: 'margin-top:14px' }),
      h('div', { style: 'display:flex;gap:8px;margin-bottom:10px' }, customInput,
        h('button', { class: 'btn sm', text: '添加', onclick: addCustom })),
      customBox,
      actions,
    );
    backdrop.append(dialog);
    document.body.append(backdrop);
  }

  private switch(on: boolean, onChange: (v: boolean) => void): HTMLElement {
    return h('button', {
      class: `switch ${on ? 'on' : ''}`,
      role: 'switch',
      'aria-checked': String(on),
      onclick: (e: MouseEvent) => {
        const next = !on;
        (e.currentTarget as HTMLElement).classList.toggle('on', next);
        (e.currentTarget as HTMLElement).setAttribute('aria-checked', String(next));
        onChange(next);
      },
    });
  }
}
