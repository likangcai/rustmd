import { describe, expect, it } from 'vitest';
import { enhanceMath, escapeXml, quoteCjkInXychart } from './plugins';
import { h } from '../ui';

describe('enhanceMath', () => {
  it('renders display math span with katex', async () => {
    const root = h('div');
    const span = h('span', { class: 'math math-display' });
    span.textContent = '\\begin{pmatrix}\na & b \\\\\nc & d\n\\end{pmatrix}';
    root.append(span);
    await enhanceMath(root);
    const rendered = root.querySelector('.math-rendered');
    expect(rendered, '原始 span 应被替换为 KaTeX 渲染结果').toBeTruthy();
    expect(root.innerHTML).toContain('katex');
    expect(root.innerHTML).toContain('mrow');
  });

  it('renders inline math span with katex', async () => {
    const root = h('div');
    const span = h('span', { class: 'math' });
    span.textContent = 'x^2 + 2x + 1';
    root.append(span);
    await enhanceMath(root);
    expect(root.querySelector('.math-rendered')).toBeTruthy();
  });
});

describe('escapeXml', () => {
  it('escapes html in sankey labels to prevent SVG XSS', () => {
    expect(escapeXml('中<img src=x onerror="alert(1)">')).toBe(
      '中&lt;img src=x onerror=&quot;alert(1)&quot;&gt;',
    );
  });
});

describe('quoteCjkInXychart', () => {
  it('quotes bare CJK tokens in xychart axis lines', () => {
    const code = 'xychart-beta\n    title "趋势"\n    x-axis [周一, 周二, 周三, 周四]\n    y-axis "数值" 0 --> 10\n    line [3, 6, 9, 7]';
    expect(quoteCjkInXychart(code)).toBe(
      'xychart-beta\n    title "趋势"\n    x-axis ["周一", "周二", "周三", "周四"]\n    y-axis "数值" 0 --> 10\n    line [3, 6, 9, 7]',
    );
  });

  it('quotes unquoted title and y-axis labels', () => {
    const code = 'xychart-beta\n    title 月度销量\n    y-axis 数值 0 --> 100\n    bar [30, 60, 90]';
    expect(quoteCjkInXychart(code)).toBe(
      'xychart-beta\n    title "月度销量"\n    y-axis "数值" 0 --> 100\n    bar [30, 60, 90]',
    );
  });

  it('leaves non-xychart code untouched', () => {
    const code = 'flowchart LR\n  A[中文] --> B';
    expect(quoteCjkInXychart(code)).toBe(code);
  });
});
