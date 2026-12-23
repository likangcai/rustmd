import { describe, expect, it } from 'vitest';
import type { BlockAnchor } from '../types';
import { findAnchorIndex, lineToPreviewY, previewYToLine } from './mapper';

const anchors: BlockAnchor[] = [
  { startLine: 1, endLine: 2, htmlId: 'blk-0' },
  { startLine: 4, endLine: 6, htmlId: 'blk-1' },
  { startLine: 8, endLine: 10, htmlId: 'blk-2' },
];

/** 在 jsdom 中构造一个带滚动容器与块元素的 DOM，模拟不均匀高度。 */
function setupDom(heights: Record<string, number>) {
  const container = document.createElement('div');
  let top = 0;
  for (const a of anchors) {
    const el = document.createElement('div');
    el.id = a.htmlId;
    el.dataset.top = String(top);
    el.style.marginTop = `${heights[a.htmlId]}px`;
    container.append(el);
    top += heights[a.htmlId];
  }
  document.body.append(container);
  // 用可控 getBoundingClientRect 模拟真实布局（不均匀高度）
  const layout: Record<string, { top: number; height: number }> = {};
  let cursor = 0;
  for (const a of anchors) {
    layout[a.htmlId] = { top: cursor, height: heights[a.htmlId] };
    cursor += heights[a.htmlId];
  }
  container.scrollTop = 0;
  container.getBoundingClientRect = () => ({ top: 0 } as DOMRect);
  for (const a of anchors) {
    const el = document.getElementById(a.htmlId)!;
    el.getBoundingClientRect = () => ({ top: layout[a.htmlId].top, height: layout[a.htmlId].height } as DOMRect);
    Object.defineProperty(el, 'offsetHeight', { value: layout[a.htmlId].height, configurable: true });
  }
  return { container, layout };
}

describe('mapper', () => {
  it('findAnchorIndex uses binary search on monotonically increasing startLine', () => {
    expect(findAnchorIndex([], 5)).toBe(-1);
    expect(findAnchorIndex(anchors, 0)).toBe(0);
    expect(findAnchorIndex(anchors, 3)).toBe(0);
    expect(findAnchorIndex(anchors, 4)).toBe(1);
    expect(findAnchorIndex(anchors, 7)).toBe(1);
    expect(findAnchorIndex(anchors, 8)).toBe(2);
    expect(findAnchorIndex(anchors, 999)).toBe(2);
  });

  it('lineToPreviewY interpolates monotonically over uneven block heights', () => {
    const { container, layout } = setupDom({ 'blk-0': 40, 'blk-1': 300, 'blk-2': 60 });
    const y1 = lineToPreviewY(anchors, 1, container)!;
    const y2 = lineToPreviewY(anchors, 4, container)!;
    const y3 = lineToPreviewY(anchors, 6, container)!;
    const y4 = lineToPreviewY(anchors, 8, container)!;
    expect(y1).toBeCloseTo(layout['blk-0'].top, 1);
    expect(y2).toBeCloseTo(layout['blk-1'].top, 1);
    expect(y3).toBeGreaterThan(y2);
    expect(y3).toBeLessThanOrEqual(layout['blk-1'].top + 300);
    expect(y4).toBeCloseTo(layout['blk-2'].top, 1);
    expect(y1).toBeLessThan(y2);
    expect(y2).toBeLessThan(y4);
    container.remove();
  });

  it('previewYToLine maps scroll Y back to source line in the matching block', () => {
    const { container, layout } = setupDom({ 'blk-0': 40, 'blk-1': 300, 'blk-2': 60 });
    expect(previewYToLine(anchors, layout['blk-0'].top, container)).toBeCloseTo(1, 0);
    expect(previewYToLine(anchors, layout['blk-1'].top, container)).toBeCloseTo(4, 0);
    expect(previewYToLine(anchors, layout['blk-2'].top + 30, container)!).toBeGreaterThanOrEqual(8);
    container.remove();
  });
});
