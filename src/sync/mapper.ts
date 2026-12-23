import type { BlockAnchor } from '../types';

function offsetTopIn(container: HTMLElement, el: HTMLElement): number {
  return el.getBoundingClientRect().top - container.getBoundingClientRect().top + container.scrollTop;
}

export function findAnchorIndex(anchors: BlockAnchor[], line: number): number {
  if (anchors.length === 0) return -1;
  let lo = 0;
  let hi = anchors.length - 1;
  let ans = 0;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (anchors[mid].startLine <= line) {
      ans = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return ans;
}

export function lineToPreviewY(
  anchors: BlockAnchor[],
  line: number,
  container: HTMLElement,
): number | null {
  const idx = findAnchorIndex(anchors, line);
  if (idx < 0) return null;
  const a = anchors[idx];
  const b = anchors[idx + 1];
  const aEl = document.getElementById(a.htmlId);
  if (!aEl) return null;
  const aY = offsetTopIn(container, aEl);
  const bEl = b ? document.getElementById(b.htmlId) : null;
  const bY = bEl ? offsetTopIn(container, bEl) : aY + aEl.offsetHeight;
  const span = Math.max(1, (b?.startLine ?? a.endLine + 1) - a.startLine);
  const ratio = Math.max(0, Math.min(1, (line - a.startLine) / span));
  return aY + (bY - aY) * ratio;
}

export function previewYToLine(
  anchors: BlockAnchor[],
  y: number,
  container: HTMLElement,
): number | null {
  if (anchors.length === 0) return null;
  let idx = 0;
  for (let i = 0; i < anchors.length; i++) {
    const el = document.getElementById(anchors[i].htmlId);
    if (!el) continue;
    if (offsetTopIn(container, el) <= y + 8) idx = i;
    else break;
  }
  const a = anchors[idx];
  const b = anchors[idx + 1];
  const aEl = document.getElementById(a.htmlId);
  if (!aEl) return null;
  const aY = offsetTopIn(container, aEl);
  const bEl = b ? document.getElementById(b.htmlId) : null;
  const bY = bEl ? offsetTopIn(container, bEl) : aY + aEl.offsetHeight;
  const ratio = bY > aY ? Math.max(0, Math.min(1, (y - aY) / (bY - aY))) : 0;
  const nextLine = b ? b.startLine : a.endLine + 1;
  return Math.round(a.startLine + (nextLine - a.startLine) * ratio);
}
