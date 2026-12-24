import { h } from '../ui';
import { buildInsertButton, buildDropdownButton, type InsertContext, type LeafItem } from './insertMenu';

const CODE_LANGS: { label: string; icon: string; iconBg?: string; iconColor?: string; lang: string | null }[] = [
  { label: '通用代码块', icon: '</>', lang: null },
  { label: 'JavaScript', icon: 'JS', iconBg: '#f0db4f', iconColor: '#323330', lang: 'javascript' },
  { label: 'TypeScript', icon: 'TS', iconBg: '#3178c6', lang: 'typescript' },
  { label: 'Python', icon: 'PY', iconBg: '#3776ab', lang: 'python' },
  { label: 'SQL', icon: 'SQL', iconBg: '#dd6b20', lang: 'sql' },
  { label: 'Shell / Bash', icon: 'SH', iconBg: '#4eaa25', lang: 'bash' },
  { label: '终端', icon: '>_', iconBg: '#323330', lang: 'console' },
  { label: 'CSS', icon: 'CSS', iconBg: '#264de4', lang: 'css' },
  { label: 'HTML', icon: 'HTML', iconBg: '#e34c26', lang: 'html' },
  { label: 'JSON', icon: '{ }', iconBg: '#8bc34a', iconColor: '#1e3a1e', lang: 'json' },
  { label: 'YAML', icon: 'YML', iconBg: '#cb171e', lang: 'yaml' },
  { label: 'XML', icon: 'XML', iconBg: '#0060ac', lang: 'xml' },
  { label: 'Rust', icon: 'RS', iconBg: '#b7410e', lang: 'rust' },
  { label: 'Go', icon: 'GO', iconBg: '#00add8', lang: 'go' },
  { label: 'C / C++', icon: 'C++', iconBg: '#00599c', lang: 'cpp' },
  { label: 'C#', icon: 'C#', iconBg: '#68217a', lang: 'csharp' },
  { label: 'Java', icon: 'JV', iconBg: '#f89820', lang: 'java' },
  { label: 'PHP', icon: 'php', iconBg: '#777bb3', lang: 'php' },
];

export function buildToolbar(getCtx: () => InsertContext | null): HTMLElement {
  const bar = h('div', { class: 'toolbar' });

  bar.append(buildInsertButton(getCtx));

  // —— 标题 ——
  bar.append(
    buildDropdownButton(
      'H',
      [1, 2, 3, 4, 5, 6].map((n) => ({
        label: `${n} 级标题`,
        icon: `H${n}`,
        run: (c: InsertContext) => c.editor.prefixLine(`${'#'.repeat(n)} `),
      })),
      getCtx,
      '标题',
    ),
  );

  // —— 文本样式 ——
  const styleItems: LeafItem[] = [
    { label: '加粗', icon: 'B', run: (c) => c.wrap('**', '**', '加粗文本') },
    { label: '斜体', icon: 'I', run: (c) => c.wrap('*', '*', '斜体文本') },
    { label: '粗斜体', icon: 'B I', run: (c) => c.wrap('***', '***', '粗斜体文本') },
    { label: '删除线', icon: 'S', run: (c) => c.wrap('~~', '~~', '删除线') },
    { label: '行内代码', icon: '</>', run: (c) => c.wrap('`', '`', 'code') },
    { label: '高亮', icon: '🖍', run: (c) => c.wrap('<mark>', '</mark>', '高亮文本') },
    { label: '标记', icon: '🖍', run: (c) => c.wrap('<mark>', '</mark>', '标记文本') },
    { label: '下划线', icon: 'U', run: (c) => c.wrap('<u>', '</u>', '下划线文本') },
    { label: '上标', icon: 'x²', run: (c) => c.wrap('<sup>', '</sup>', '2') },
    { label: '下标', icon: 'x₂', run: (c) => c.wrap('<sub>', '</sub>', '2') },
    { label: '居中文本', icon: '≡', run: (c) => c.wrap('<div align="center">\n\n', '\n\n</div>', '居中文本') },
    { label: '文字颜色', icon: '🎨', run: (c) => c.wrap('<span style="color:#e74c3c">', '</span>', '彩色文字') },
  ];
  bar.append(buildDropdownButton('A', styleItems, getCtx, '文本样式'));

  bar.append(h('div', { class: 'sep' }));

  // —— 列表 ——
  const listItems: LeafItem[] = [
    { label: '无序列表', icon: '≡', run: (c) => c.editor.prefixLine('- ') },
    { label: '有序列表', icon: '1.', run: (c) => c.editor.prefixLine('1. ') },
    { label: '任务列表', icon: '☑', run: (c) => c.editor.prefixLine('- [ ] ') },
    {
      label: '定义列表',
      icon: '📖',
      run: (c) => c.insert('\n<dl>\n<dt>术语</dt>\n<dd>定义内容</dd>\n</dl>\n'),
    },
    { label: '列表项内代码', icon: '</>', run: (c) => c.insert('- 列表项 `代码`') },
    { label: '列表内引用', icon: '❝', run: (c) => c.insert('- 列表项\n\n  > 引用内容') },
  ];
  bar.append(buildDropdownButton('列表', listItems, getCtx));

  // —— 代码块 ——
  // 保留每语言的彩色 monogram 徽标（icon/iconBg/iconColor），此前硬编码 '</>' 导致全部图标退化
  const codeItems: LeafItem[] = CODE_LANGS.map(({ label, icon, iconBg, iconColor, lang }) => ({
    label,
    icon,
    iconBg,
    iconColor,
    lang,
    run: (c: InsertContext) =>
      c.wrap(`\n\`\`\`${lang ?? ''}\n`, '\n```\n', '代码'),
  }));
  bar.append(buildDropdownButton('代码块', codeItems, getCtx));

  // —— 表格 ——
  const tableItems: LeafItem[] = [
    { label: '基本表格', icon: '⊞', run: (c) => c.insert('\n| 列一 | 列二 |\n|---|---|\n| 内容 | 内容 |\n') },
    {
      label: '对齐表格',
      icon: '⇹',
      run: (c) => c.insert('\n| 左对齐 | 居中 | 右对齐 |\n|:---|:---:|---:|\n| 内容 | 内容 | 内容 |\n'),
    },
    {
      label: '带标题表格',
      icon: '📋',
      run: (c) =>
        c.insert(
          '\n<table>\n<caption>表格标题</caption>\n<tr><th>列一</th><th>列二</th></tr>\n<tr><td>内容</td><td>内容</td></tr>\n</table>\n',
        ),
    },
    {
      label: '单元格换行',
      icon: '↵',
      run: (c) => c.insert('\n| 列一 | 列二 |\n|---|---|\n| 第一行<br>第二行 | 内容 |\n'),
    },
  ];
  bar.append(buildDropdownButton('表格', tableItems, getCtx));

  bar.append(h('div', { class: 'sep' }));

  const simple: Tool[] = [
    { label: '引用', title: '引用', run: (c) => c.editor.prefixLine('> ') },
    { label: '缩进', title: '缩进 2 汉字', run: (c) => c.editor.prefixLine('　　'), sep: true },
    { label: '链接', title: '链接', run: (c) => c.wrap('[', '](https://)', '链接文字'), sep: true },
    { label: '图片', title: '图片', run: (c) => c.wrap('![', '](image.png)', '图片描述') },
    { label: '公式', title: '行内公式', run: (c) => c.wrap('$', '$', 'x^2') },
    {
      label: 'Mermaid',
      title: 'Mermaid 图表',
      run: (c) => c.insert('\n```mermaid\nflowchart LR\n  A --> B\n```\n'),
    },
  ];
  for (const tool of simple) {
    if (tool.sep) bar.append(h('div', { class: 'sep' }));
    bar.append(
      h('button', {
        class: 'tool-btn',
        title: tool.title,
        text: tool.label,
        onclick: () => {
          const ctx = getCtx();
          if (ctx) tool.run(ctx);
        },
      }),
    );
  }
  return bar;
}

interface Tool {
  label: string;
  title: string;
  run: (ctx: InsertContext) => void;
  sep?: boolean;
}
