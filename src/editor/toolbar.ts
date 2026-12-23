import { h } from '../ui';
import type { CodeEditor } from './cm';

interface Tool {
  label: string;
  title: string;
  run: (editor: CodeEditor) => void;
  sep?: boolean;
}

export function buildToolbar(editor: () => CodeEditor | null): HTMLElement {
  const tools: Tool[] = [
    { label: 'H1', title: '一级标题', run: (e) => e.prefixLine('# ') },
    { label: 'H2', title: '二级标题', run: (e) => e.prefixLine('## ') },
    { label: 'H3', title: '三级标题', run: (e) => e.prefixLine('### ') },
    { label: 'B', title: '加粗', run: (e) => e.wrapSelection('**', '**', '加粗文本'), sep: true },
    { label: 'I', title: '斜体', run: (e) => e.wrapSelection('*', '*', '斜体文本') },
    { label: 'S', title: '删除线', run: (e) => e.wrapSelection('~~', '~~', '删除线') },
    { label: '`', title: '行内代码', run: (e) => e.wrapSelection('`', '`', 'code') },
    { label: '列表', title: '无序列表', run: (e) => e.prefixLine('- '), sep: true },
    { label: '有序', title: '有序列表', run: (e) => e.prefixLine('1. ') },
    { label: '引用', title: '引用', run: (e) => e.prefixLine('> ') },
    { label: '代码', title: '代码块', run: (e) => e.wrapSelection('```\n', '\n```', '代码') },
    { label: '表格', title: '插入表格', run: (e) => e.insertText('\n| 列一 | 列二 |\n|---|---|\n| 内容 | 内容 |\n') },
    { label: '分割线', title: '分割线', run: (e) => e.insertText('\n---\n') },
    { label: '链接', title: '链接', run: (e) => e.wrapSelection('[', '](https://)', '链接文字'), sep: true },
    { label: '图片', title: '图片', run: (e) => e.wrapSelection('![', '](image.png)', '图片描述') },
    { label: '公式', title: '行内公式', run: (e) => e.wrapSelection('$', '$', 'x^2') },
    { label: '块公式', title: '块公式', run: (e) => e.wrapSelection('\n$$\n', '\n$$\n', 'E = mc^2') },
    { label: 'Mermaid', title: 'Mermaid 图表', run: (e) => e.insertText('\n```mermaid\nflowchart LR\n  A --> B\n```\n') },
  ];
  const bar = h('div', { class: 'toolbar' });
  for (const tool of tools) {
    if (tool.sep) bar.append(h('div', { class: 'sep' }));
    bar.append(
      h('button', {
        class: 'tool-btn',
        title: tool.title,
        text: tool.label,
        onclick: () => {
          const ed = editor();
          if (ed) tool.run(ed);
        },
      }),
    );
  }
  return bar;
}
