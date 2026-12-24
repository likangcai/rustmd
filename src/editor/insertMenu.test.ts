import { describe, expect, it } from 'vitest';
import { buildInsertMenu, buildMainMenu, buildStaticToc, EMOJI_CATEGORIES, CHAR_CATEGORIES, type LeafItem } from './insertMenu';
import type { TocItem } from '../types';

describe('代码块下拉彩色徽标', () => {
  it('顶层叶子条目渲染彩色语言徽标而非灰色文本', () => {
    const menu = buildMainMenu({ insert: () => {} } as never, [
      { label: 'JavaScript', icon: 'JS', iconBg: '#f0db4f', iconColor: '#323330', lang: 'javascript', run: () => {} },
      { label: 'SQL', icon: '🗄', lang: 'sql', run: () => {} },
    ]);
    const badge = menu.querySelector('.lang-badge');
    expect(badge, '带 iconBg 的条目应渲染 lang-badge 徽标').toBeTruthy();
    expect((badge as HTMLElement).style.background).toBe('rgb(240, 219, 79)');
    expect(menu.querySelectorAll('.lang-badge').length).toBe(1);
  });
});

describe('插入菜单数据完整性', () => {
  const menu = buildInsertMenu();

  it('包含用户要求的全部一级入口', () => {
    const labels = menu.map((m) => m.label);
    for (const expected of ['链接 / 图片', '音视频', 'HTML 布局', '数学公式', 'Mermaid 图表', 'Emoji 图', '特殊字符', '目录 TOC', '标注 / Badge']) {
      expect(labels, `缺少入口: ${expected}`).toContain(expected);
    }
  });

  it('所有子菜单项均含 label/icon/run', () => {
    const walk = (entries: typeof menu) => {
      for (const entry of entries) {
        if ('categories' in entry) {
          for (const cat of entry.categories) {
            expect(cat.chars.length, `${entry.label}/${cat.name} 不应为空`).toBeGreaterThan(0);
          }
        } else if ('items' in entry) {
          expect(entry.items.length, `${entry.label} 子项不应为空`).toBeGreaterThan(0);
          for (const item of entry.items) walk([item as never]);
        } else {
          expect(entry.label.length).toBeGreaterThan(0);
          expect(typeof entry.run).toBe('function');
        }
      }
    };
    walk(menu);
  });

  it('Mermaid 图表覆盖全部 17 种', () => {
    const mermaid = menu.find((m) => m.label === 'Mermaid 图表')!;
    expect((mermaid as { items: LeafItem[] }).items.length).toBe(17);
  });

  it('链接/图片包含全部 10 项', () => {
    const group = menu.find((m) => m.label === '链接 / 图片')!;
    expect((group as { items: LeafItem[] }).items.length).toBe(10);
  });

  it('Emoji 分类覆盖 13 类且总量充足', () => {
    expect(EMOJI_CATEGORIES.map((c) => c.name)).toEqual([
      '表情', '人物', '动作', '自然', '食品', '出行', '活动', '物品', '穿戴', '符号', '形状', '旗帜', '数字',
    ]);
    const total = EMOJI_CATEGORIES.reduce((n, c) => n + c.chars.length, 0);
    expect(total).toBeGreaterThan(200);
  });

  it('特殊字符分类数据完整', () => {
    expect(CHAR_CATEGORIES.map((c) => c.name)).toEqual(['箭头符号', '装饰符号', '希腊/数学符号']);
  });
});

describe('静态目录生成', () => {
  it('按标题层级生成嵌套列表', () => {
    const toc: TocItem[] = [
      { level: 1, text: '第一章', sourceLine: 1, anchorId: 'ch1' },
      { level: 2, text: '第一节', sourceLine: 3, anchorId: 's1' },
      { level: 2, text: '第二节', sourceLine: 5, anchorId: 's2' },
      { level: 1, text: '第二章', sourceLine: 7, anchorId: 'ch2' },
    ];
    const out = buildStaticToc(toc);
    expect(out).toContain('[第一章](#ch1)');
    expect(out).toContain('  - [第一节](#s1)');
    expect(out).toContain('[第二章](#ch2)');
  });

  it('空目录返回占位', () => {
    expect(buildStaticToc([])).toContain('暂无标题');
  });
});
