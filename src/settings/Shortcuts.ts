import { t } from '../i18n';
import { h, toast } from '../ui';

export class Shortcuts {
  readonly element: HTMLElement;

  constructor() {
    const table = h('table', { class: 'shortcut-table' });
    const rows: [string, string][] = [
      ['切换阅读 / 编辑', 'Ctrl / Cmd + E'],
      ['保存', 'Ctrl / Cmd + S'],
      ['另存为', 'Ctrl / Cmd + Shift + S'],
      ['查找', 'Ctrl / Cmd + F'],
      ['聚焦插入工具栏', 'Ctrl / Cmd + T'],
      ['关闭标签', 'Ctrl / Cmd + W（WebView2 若拦截请用鼠标中键）'],
      ['设置', 'Ctrl / Cmd + ,'],
      ['缩放预览', 'Ctrl / Cmd + 滚轮 / Ctrl ±'],
      ['恢复 100% 缩放', 'Ctrl / Cmd + 0'],
      ['打开文件', 'Ctrl / Cmd + O'],
      ['新建文档', 'Ctrl / Cmd + N'],
      ['打印 / 另存 PDF', 'Ctrl / Cmd + P'],
      ['撤销 / 重做', 'Ctrl / Cmd + Z / Shift + Z'],
      ['加粗 / 斜体', 'Ctrl / Cmd + B / I'],
      ['中键关闭标签', '鼠标中键'],
    ];
    for (const [label, keys] of rows) {
      table.append(h('tr', {}, h('td', { text: label }), h('td', {}, h('kbd', { text: keys }))));
    }
    this.element = h('div', {},
      h('h2', { text: t('shortcuts') }),
      h('p', { class: 'page-desc', text: '默认快捷键表；后续版本支持自定义录制与冲突检测。' }),
      h('div', { style: 'margin-bottom:14px' },
        h('button', {
          class: 'btn sm',
          text: '恢复默认',
          onclick: () => toast('当前已为默认快捷键表', 'info'),
        }),
      ),
      table,
    );
  }
}
