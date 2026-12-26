/**
 * 计算让激活标签完整进入标签条视口所需的 scrollLeft。
 * 返回值直接赋给 scrollLeft（同步定位），避免 smooth 动画被高频重渲染打断
 * 导致激活标签停留在视口外。
 */
export function computeTabScrollLeft(
  scrollLeft: number,
  tabLeft: number,
  tabRight: number,
  viewportWidth: number,
  pad = 4,
): number {
  if (tabLeft < scrollLeft + pad) {
    return Math.max(0, tabLeft - pad);
  }
  if (tabRight > scrollLeft + viewportWidth - pad) {
    return Math.max(0, tabRight - viewportWidth + pad);
  }
  return scrollLeft;
}
