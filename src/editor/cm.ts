import { Compartment, EditorState, type Extension } from '@codemirror/state';
import {
  EditorView,
  drawSelection,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
} from '@codemirror/view';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { HighlightStyle, bracketMatching, syntaxHighlighting } from '@codemirror/language';
import { highlightSelectionMatches, searchKeymap } from '@codemirror/search';
import { tags } from '@lezer/highlight';
import { commonLanguages, languageForExt } from './languages';
import { rustmdHighlight } from './highlight';

const highlightStyle = HighlightStyle.define([
  { tag: tags.heading1, color: 'var(--accent)', fontWeight: '700', fontSize: '1.25em' },
  { tag: tags.heading2, color: 'var(--accent)', fontWeight: '700', fontSize: '1.15em' },
  { tag: [tags.heading3, tags.heading4, tags.heading5, tags.heading6], color: 'var(--accent)', fontWeight: '600' },
  { tag: tags.strong, fontWeight: '700' },
  { tag: tags.emphasis, fontStyle: 'italic' },
  { tag: tags.link, color: 'var(--accent)', textDecoration: 'underline' },
  { tag: tags.url, color: 'var(--accent)' },
  { tag: tags.quote, color: 'var(--text-muted)' },
  { tag: [tags.monospace, tags.literal], color: 'var(--success)' },
  { tag: tags.keyword, color: '#c678dd' },
  { tag: tags.string, color: '#98c379' },
  { tag: tags.comment, color: 'var(--text-faint)', fontStyle: 'italic' },
  { tag: tags.number, color: '#d19a66' },
  { tag: tags.processingInstruction, color: 'var(--text-faint)' },
]);

export interface CodeEditorCallbacks {
  onChange?: (content: string) => void;
  onCursor?: (line: number) => void;
  onScroll?: () => void;
}

export class CodeEditor {
  readonly view: EditorView;
  private syntaxComp = new Compartment();
  private readOnlyComp = new Compartment();
  private themeComp = new Compartment();
  private wrapComp = new Compartment();
  private suppressChange = false;
  /** 文档语法模式：markdown 渲染栈 / 按扩展名的代码语言 / 纯文本 */
  private syntaxMode: { kind: 'markdown' } | { kind: 'code'; ext: string | null } = { kind: 'markdown' };
  private syntaxOn = true;

  constructor(
    host: HTMLElement,
    content: string,
    private callbacks: CodeEditorCallbacks = {},
    options: { syntaxHighlight?: boolean; fontSize?: number; readOnly?: boolean; plainText?: boolean; lineWrap?: boolean } = {},
  ) {
    const state = EditorState.create({
      doc: content,
      extensions: [
        lineNumbers(),
        highlightActiveLineGutter(),
        highlightActiveLine(),
        drawSelection(),
        history(),
        bracketMatching(),
        highlightSelectionMatches(),
        // Markdown 自动换行：长行不再横向无限延伸撑破布局；经 Compartment 随标签类型切换
        this.wrapComp.of(options.lineWrap ? EditorView.lineWrapping : []),
        keymap.of([...defaultKeymap, ...historyKeymap, ...searchKeymap, indentWithTab]),
        syntaxHighlighting(highlightStyle),
        this.syntaxComp.of(
          options.syntaxHighlight === false || options.plainText
            ? []
            : [markdown({ base: markdownLanguage, codeLanguages: commonLanguages }), rustmdHighlight],
        ),
        this.readOnlyComp.of([EditorState.readOnly.of(!!options.readOnly)]),
        this.themeComp.of(this.buildTheme(options.fontSize ?? 14)),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !this.suppressChange) {
            this.callbacks.onChange?.(update.state.doc.toString());
          }
          if (update.selectionSet || update.docChanged) {
            const line = update.state.doc.lineAt(update.state.selection.main.head).number;
            this.callbacks.onCursor?.(line);
          }
        }),
        EditorView.domEventHandlers({
          scroll: () => {
            this.callbacks.onScroll?.();
            return false;
          },
        }),
      ],
    });
    this.view = new EditorView({ state, parent: host });
  }

  private buildTheme(fontSize: number): Extension {
    return EditorView.theme({
      '&': { fontSize: `${fontSize}px` },
      '.cm-md-math': { color: 'var(--accent)', backgroundColor: 'var(--accent-soft)', borderRadius: '3px' },
      '.cm-md-wiki': { color: 'var(--success)', fontWeight: '600' },
      '.cm-md-mermaid': { color: '#9b59b6' },
    });
  }

  setContent(content: string) {
    this.suppressChange = true;
    this.view.dispatch({
      changes: { from: 0, to: this.view.state.doc.length, insert: content },
    });
    this.suppressChange = false;
  }

  getContent() {
    return this.view.state.doc.toString();
  }

  /**
   * 一次性设置语法状态（开关 + 模式），避免多次 reconfigure 竞态。
   * mode: 'markdown' = Markdown 渲染栈；{ kind:'code', ext } = 按扩展名的代码语言（null = 纯文本）。
   */
  async setSyntaxState(on: boolean, mode: { kind: 'markdown' } | { kind: 'code'; ext: string | null }) {
    this.syntaxOn = on;
    this.syntaxMode = mode;
    await this.applySyntaxMode();
  }

  setSyntaxHighlight(enabled: boolean) {
    this.syntaxOn = enabled;
    void this.applySyntaxMode();
  }

  private async applySyntaxMode() {
    if (!this.syntaxOn) {
      this.view.dispatch({ effects: this.syntaxComp.reconfigure([]) });
      return;
    }
    if (this.syntaxMode.kind === 'markdown') {
      this.view.dispatch({
        effects: this.syntaxComp.reconfigure([
          markdown({ base: markdownLanguage, codeLanguages: commonLanguages }),
          rustmdHighlight,
        ]),
      });
      return;
    }
    const ext = this.syntaxMode.ext;
    if (ext) {
      const desc = languageForExt(ext);
      if (desc) {
        // 先切到纯文本，再异步加载语言包，避免阻塞切换
        this.view.dispatch({ effects: this.syntaxComp.reconfigure([]) });
        const support = await desc.load().catch(() => null);
        if (support) {
          this.view.dispatch({ effects: this.syntaxComp.reconfigure([syntaxHighlighting(highlightStyle), support]) });
        }
        return;
      }
    }
    this.view.dispatch({ effects: this.syntaxComp.reconfigure([]) });
  }

  setFontSize(size: number) {
    this.view.dispatch({ effects: this.themeComp.reconfigure(this.buildTheme(size)) });
  }

  setReadOnly(readOnly: boolean) {
    this.view.dispatch({ effects: this.readOnlyComp.reconfigure([EditorState.readOnly.of(readOnly)]) });
  }

  /** 按文件类型切换自动换行（Markdown 换行，代码文件横向滚动）。 */
  setLineWrap(on: boolean) {
    this.view.dispatch({ effects: this.wrapComp.reconfigure(on ? EditorView.lineWrapping : []) });
  }

  getTopLine(): number {
    const scroll = this.view.scrollDOM;
    const top = scroll.scrollTop;
    const block = this.view.lineBlockAtHeight(top);
    return this.view.state.doc.lineAt(block.from).number;
  }

  getScrollTop(): number {
    return this.view.scrollDOM.scrollTop;
  }

  setScrollTop(top: number) {
    this.view.scrollDOM.scrollTop = top;
  }

  scrollToLine(line: number, flash = false, focus = true) {
    const clamped = Math.max(1, Math.min(line, this.view.state.doc.lines));
    const info = this.view.state.doc.line(clamped);
    this.view.dispatch({
      selection: { anchor: info.from },
      effects: EditorView.scrollIntoView(info.from, { y: 'start' }),
    });
    if (focus) this.view.focus();
    if (flash) {
      this.view.dom.classList.add('md-flash');
      setTimeout(() => this.view.dom.classList.remove('md-flash'), 1100);
    }
  }

  insertText(text: string) {
    const sel = this.view.state.selection.main;
    this.view.dispatch({
      changes: { from: sel.from, to: sel.to, insert: text },
      selection: { anchor: sel.from + text.length },
    });
    this.view.focus();
  }

  wrapSelection(prefix: string, suffix = prefix, placeholder = '文本') {
    const sel = this.view.state.selection.main;
    const selected = this.view.state.sliceDoc(sel.from, sel.to) || placeholder;
    const insert = `${prefix}${selected}${suffix}`;
    this.view.dispatch({
      changes: { from: sel.from, to: sel.to, insert },
      selection: { anchor: sel.from + prefix.length, head: sel.from + prefix.length + selected.length },
    });
    this.view.focus();
  }

  prefixLine(prefix: string) {
    const sel = this.view.state.selection.main;
    const line = this.view.state.doc.lineAt(sel.from);
    this.view.dispatch({
      changes: { from: line.from, insert: prefix },
      selection: { anchor: sel.from + prefix.length },
    });
    this.view.focus();
  }

  undo() {
    return true;
  }

  focus() {
    this.view.focus();
  }

  destroy() {
    this.view.destroy();
  }
}
