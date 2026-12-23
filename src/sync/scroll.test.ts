import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { BlockAnchor } from '../types';
import { ScrollSync } from './scroll';

const anchors: BlockAnchor[] = [
  { startLine: 1, endLine: 2, htmlId: 'blk-0' },
  { startLine: 4, endLine: 6, htmlId: 'blk-1' },
  { startLine: 8, endLine: 10, htmlId: 'blk-2' },
];

/** previewEl 同时是滚动容器与块元素父节点，与真实 DOM 结构一致。 */
function setupDom() {
  const previewEl = document.createElement('div');
  let top = 0;
  for (const a of anchors) {
    const el = document.createElement('div');
    el.id = a.htmlId;
    const topAt = top;
    // 真实 DOM 中 getBoundingClientRect().top 随容器滚动变化（相对视口）
    el.getBoundingClientRect = () => ({ top: topAt - previewEl.scrollTop, height: 100 } as DOMRect);
    Object.defineProperty(el, 'offsetHeight', { value: 100, configurable: true });
    previewEl.append(el);
    top += 100;
  }
  previewEl.getBoundingClientRect = () => ({ top: 0 } as DOMRect);
  document.body.append(previewEl);
  const editorEl = document.createElement('div');
  return { editorEl, previewEl };
}

let rafQueue: FrameRequestCallback[] = [];
function flushRaf() {
  const queue = rafQueue;
  rafQueue = [];
  for (const cb of queue) cb(0);
}

describe('ScrollSync', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    rafQueue = [];
    vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => {
      rafQueue.push(cb);
      return rafQueue.length;
    });
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    document.body.replaceChildren();
  });

  it('editor scroll drives preview, and programmatic preview scroll does not feed back', () => {
    const { editorEl, previewEl } = setupDom();
    const onEditorScroll = vi.fn((y: number) => { previewEl.scrollTop = y; });
    const onPreviewScroll = vi.fn();
    const sync = new ScrollSync({
      editorTopLine: () => 4,
      previewScrollTop: () => previewEl.scrollTop,
      onEditorScroll,
      onPreviewScroll,
    });
    sync.setAnchors(anchors);
    sync.attach(editorEl, previewEl);

    editorEl.dispatchEvent(new Event('scroll'));
    flushRaf();
    expect(onEditorScroll).toHaveBeenCalledTimes(1);
    expect(onEditorScroll.mock.calls[0][0]).toBeCloseTo(100, 1);

    previewEl.dispatchEvent(new Event('scroll'));
    flushRaf();
    expect(onPreviewScroll).not.toHaveBeenCalled();
    sync.detach();
  });

  it('scrollend resets programmatic flag so real user preview scroll can drive editor', () => {
    const { editorEl, previewEl } = setupDom();
    const onEditorScroll = vi.fn();
    const onPreviewScroll = vi.fn((line: number) => { editorEl.scrollTop = line; });
    const sync = new ScrollSync({
      editorTopLine: () => 1,
      previewScrollTop: () => previewEl.scrollTop,
      onEditorScroll,
      onPreviewScroll,
    });
    sync.setAnchors(anchors);
    sync.attach(editorEl, previewEl);

    sync.runProgrammatic(() => { previewEl.scrollTop = 100; });
    previewEl.dispatchEvent(new Event('scroll'));
    flushRaf();
    expect(onPreviewScroll).not.toHaveBeenCalled();

    previewEl.dispatchEvent(new Event('scrollend'));
    previewEl.scrollTop = 200;
    previewEl.dispatchEvent(new Event('scroll'));
    flushRaf();
    expect(onPreviewScroll).toHaveBeenCalledTimes(1);
    expect(onPreviewScroll.mock.calls[0][0]).toBeGreaterThanOrEqual(8);
    sync.detach();
  });

  it('fallback timer also resets programmatic flag when scrollend never fires', () => {
    const { editorEl, previewEl } = setupDom();
    const onPreviewScroll = vi.fn();
    const sync = new ScrollSync({
      editorTopLine: () => 1,
      previewScrollTop: () => previewEl.scrollTop,
      onEditorScroll: () => {},
      onPreviewScroll,
    });
    sync.setAnchors(anchors);
    sync.attach(editorEl, previewEl);

    sync.runProgrammatic(() => { previewEl.scrollTop = 100; });
    previewEl.dispatchEvent(new Event('scroll'));
    flushRaf();
    expect(onPreviewScroll).not.toHaveBeenCalled();

    vi.advanceTimersByTime(200);
    previewEl.dispatchEvent(new Event('scroll'));
    flushRaf();
    expect(onPreviewScroll).toHaveBeenCalledTimes(1);
    sync.detach();
  });

  it('disabled sync or missing anchors never triggers callbacks', () => {
    const { editorEl, previewEl } = setupDom();
    const onEditorScroll = vi.fn();
    const sync = new ScrollSync({
      editorTopLine: () => 4,
      previewScrollTop: () => 0,
      onEditorScroll,
      onPreviewScroll: () => {},
    });
    sync.setAnchors(anchors);
    sync.setEnabled(false);
    sync.attach(editorEl, previewEl);
    editorEl.dispatchEvent(new Event('scroll'));
    expect(onEditorScroll).not.toHaveBeenCalled();

    sync.setEnabled(true);
    sync.setAnchors([]);
    editorEl.dispatchEvent(new Event('scroll'));
    expect(onEditorScroll).not.toHaveBeenCalled();
    sync.detach();
  });
});
