import { describe, expect, it } from 'vitest';
import { enhanceMath } from './plugins';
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
