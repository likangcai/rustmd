import { describe, expect, it } from 'vitest';
import { computeTabScrollLeft } from './tabScroll';

describe('computeTabScrollLeft', () => {
  it('激活标签已完整可见时不滚动', () => {
    expect(computeTabScrollLeft(100, 120, 240, 400)).toBe(100);
  });

  it('激活标签被右侧裁切时向右滚动到完整可见', () => {
    // 视口 [0, 400]，标签 [330, 460]
    expect(computeTabScrollLeft(0, 330, 460, 400)).toBe(64);
  });

  it('激活标签被左侧裁切时向左滚动到完整可见', () => {
    // 视口 [200, 600]，标签 [120, 240]
    expect(computeTabScrollLeft(200, 120, 240, 400)).toBe(116);
  });

  it('靠近开头时向左滚动下限为 0', () => {
    expect(computeTabScrollLeft(50, 2, 100, 400)).toBe(0);
  });

  it('连续打开多个标签每次都能定位到最右侧激活标签', () => {
    let scrollLeft = 0;
    const width = 108;
    const viewport = 1044;
    for (let i = 1; i <= 20; i++) {
      scrollLeft = computeTabScrollLeft(scrollLeft, (i - 1) * width, i * width, viewport);
      expect(scrollLeft).toBeGreaterThanOrEqual(0);
      expect(i * width).toBeLessThanOrEqual(scrollLeft + viewport - 4 + 0.001);
    }
  });
});
