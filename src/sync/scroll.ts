import type { BlockAnchor } from '../types';
import { lineToPreviewY, previewYToLine } from './mapper';

export interface ScrollSyncCallbacks {
  editorTopLine: () => number;
  previewScrollTop: () => number;
  onEditorScroll: (line: number) => void;
  onPreviewScroll: (line: number) => void;
}

export class ScrollSync {
  private anchors: BlockAnchor[] = [];
  private enabled = true;
  private programmatic = false;
  private resetTimer: number | null = null;
  private direction: 'editor' | 'preview' | null = null;
  private lastTrigger = 0;
  private rafEditor = 0;
  private rafPreview = 0;
  private editorEl: HTMLElement | null = null;
  private previewEl: HTMLElement | null = null;
  private cleanups: (() => void)[] = [];

  constructor(private callbacks: ScrollSyncCallbacks) {}

  attach(editorScrollEl: HTMLElement, previewScrollEl: HTMLElement) {
    this.detach();
    this.editorEl = editorScrollEl;
    this.previewEl = previewScrollEl;
    const onEditor = () => {
      if (this.rafEditor) return;
      this.rafEditor = requestAnimationFrame(() => {
        this.rafEditor = 0;
        this.handle('editor');
      });
    };
    const onPreview = () => {
      if (this.rafPreview) return;
      this.rafPreview = requestAnimationFrame(() => {
        this.rafPreview = 0;
        this.handle('preview');
      });
    };
    const onEnd = () => this.resetProgrammatic();
    editorScrollEl.addEventListener('scroll', onEditor, { passive: true });
    previewScrollEl.addEventListener('scroll', onPreview, { passive: true });
    editorScrollEl.addEventListener('scrollend', onEnd);
    previewScrollEl.addEventListener('scrollend', onEnd);
    this.cleanups.push(() => {
      editorScrollEl.removeEventListener('scroll', onEditor);
      previewScrollEl.removeEventListener('scroll', onPreview);
      editorScrollEl.removeEventListener('scrollend', onEnd);
      previewScrollEl.removeEventListener('scrollend', onEnd);
    });
  }

  detach() {
    for (const fn of this.cleanups) fn();
    this.cleanups = [];
    this.editorEl = null;
    this.previewEl = null;
  }

  setAnchors(anchors: BlockAnchor[]) {
    this.anchors = anchors;
  }

  setEnabled(enabled: boolean) {
    this.enabled = enabled;
    if (!enabled) this.direction = null;
  }

  private resetProgrammatic() {
    this.programmatic = false;
    if (this.resetTimer !== null) {
      clearTimeout(this.resetTimer);
      this.resetTimer = null;
    }
  }

  runProgrammatic(fn: () => void) {
    this.programmatic = true;
    if (this.resetTimer !== null) clearTimeout(this.resetTimer);
    fn();
    this.resetTimer = window.setTimeout(() => this.resetProgrammatic(), 180);
  }

  private handle(source: 'editor' | 'preview') {
    if (!this.enabled || this.programmatic || this.anchors.length === 0) return;
    const now = performance.now();
    if (this.direction && this.direction !== source && now - this.lastTrigger < 260) return;
    this.direction = source;
    this.lastTrigger = now;
    if (source === 'editor') {
      const line = this.callbacks.editorTopLine();
      const y = lineToPreviewY(this.anchors, line, this.previewEl!);
      if (y !== null) {
        this.runProgrammatic(() => this.callbacks.onEditorScroll(y));
      }
    } else {
      const y = this.callbacks.previewScrollTop();
      const line = previewYToLine(this.anchors, y, this.previewEl!);
      if (line !== null) {
        this.runProgrammatic(() => this.callbacks.onPreviewScroll(line));
      }
    }
  }
}
