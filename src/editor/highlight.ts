import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate } from '@codemirror/view';
import { RangeSetBuilder } from '@codemirror/state';

const mathMark = Decoration.mark({ class: 'cm-md-math' });
const wikiMark = Decoration.mark({ class: 'cm-md-wiki' });
const mermaidMark = Decoration.mark({ class: 'cm-md-mermaid' });

function buildDecorations(view: EditorView): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  const { from, to } = view.viewport;
  const text = view.state.doc.sliceString(from, to);
  const matches: { from: number; to: number; deco: Decoration }[] = [];
  const push = (start: number, end: number, deco: Decoration) => {
    matches.push({ from: from + start, to: from + end, deco });
  };

  // Display math $$...$$ and inline math $...$
  const mathRe = /\$\$[\s\S]+?\$\$|\$[^$\n]+\$/g;
  let m: RegExpExecArray | null;
  while ((m = mathRe.exec(text)) !== null) {
    push(m.index, m.index + m[0].length, mathMark);
  }
  // Wiki anchors [[#...]]
  const wikiRe = /\[\[#[^\]]+\]\]/g;
  while ((m = wikiRe.exec(text)) !== null) {
    push(m.index, m.index + m[0].length, wikiMark);
  }
  // Mermaid fence content
  const fenceRe = /```mermaid\n[\s\S]*?```/g;
  while ((m = fenceRe.exec(text)) !== null) {
    push(m.index, m.index + m[0].length, mermaidMark);
  }

  matches.sort((a, b) => a.from - b.from || a.to - b.to);
  let last = -1;
  for (const item of matches) {
    if (item.from >= last && item.to > item.from) {
      builder.add(item.from, item.to, item.deco);
      last = item.to;
    }
  }
  return builder.finish();
}

export const rustmdHighlight = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = buildDecorations(view);
    }
    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) {
        this.decorations = buildDecorations(update.view);
      }
    }
  },
  { decorations: (v) => v.decorations },
);
