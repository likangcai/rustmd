import { h } from '../ui';

let mathCssLoaded = false;

export function slugify(text: string): string {
  let slug = '';
  let lastDash = false;
  for (const ch of text) {
    if (/[\p{L}\p{N}_\-]/u.test(ch)) {
      slug += ch.toLowerCase();
      lastDash = false;
    } else if (!lastDash && slug.length > 0) {
      slug += '-';
      lastDash = true;
    }
  }
  slug = slug.replace(/^-|-$/g, '');
  return slug || 'section';
}

export async function enhanceMath(root: HTMLElement): Promise<void> {
  const nodes = Array.from(root.querySelectorAll<HTMLElement>('span.math'));
  if (nodes.length === 0) return;
  try {
    if (!mathCssLoaded) {
      await import('katex/dist/katex.min.css');
      mathCssLoaded = true;
    }
    const katex = await import('katex');
    for (const node of nodes) {
      const display = node.classList.contains('math-display');
      const latex = node.textContent ?? '';
      try {
        const html = katex.default.renderToString(latex, {
          displayMode: display,
          throwOnError: false,
          strict: false,
        });
        const wrap = h('span', { class: display ? 'math-rendered display' : 'math-rendered' });
        wrap.innerHTML = html;
        node.replaceWith(wrap);
      } catch {
        node.title = `公式渲染失败: ${latex}`;
      }
    }
  } catch (e) {
    console.warn('katex load failed', e);
  }
}

/**
 * xychart-beta 词法器不接受未加引号的中文（Lexical error），
 * 渲染前为 title / x-axis / y-axis 行中含中文的裸 token 自动补双引号；
 * 已加引号的段、数字与箭头表达式原样保留。
 */
export function quoteCjkInXychart(code: string): string {
  if (!/xychart-beta/.test(code)) return code;
  return code
    .split('\n')
    .map((line) => {
      const m = /^(\s*)(title|x-axis|y-axis|bar|line)(\s+)(.*)$/.exec(line);
      if (!m) return line;
      return `${m[1]}${m[2]} ${quoteBareCjk(m[4])}`;
    })
    .join('\n');
}

const CJK_CHAR = /[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\uff01-\uff60]/;

interface SankeyAliases {
  source: string;
  mapping: Map<string, string>;
}

/**
 * sankey 的 CSV 词法器不支持中文节点名（裸写/加引号均失败）：
 * 为含中文的节点生成 ASCII 别名（N1/N2…）用于渲染，渲染后再把 SVG 标签替换回原文。
 */
function extractSankeyAliases(code: string): SankeyAliases | null {
  if (!/^\s*sankey(-beta)?\s*$/m.test(code)) return null;
  const mapping = new Map<string, string>();
  const source = code
    .split('\n')
    .map((line) => {
      if (!line.includes(',')) return line;
      const cells = line.split(',').map((cell) => {
        const t = cell.trim();
        if (!t || !CJK_CHAR.test(t)) return cell;
        if (!mapping.has(t)) mapping.set(t, `N${mapping.size + 1}`);
        return `"${mapping.get(t)}"`;
      });
      return cells.join(',');
    })
    .join('\n');
  if (mapping.size === 0) return null;
  return { source, mapping };
}

/** 把渲染出的 SVG 中的 ASCII 别名替换回原始中文标签（实体转义防 XSS）。 */
export function escapeXml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function restoreSankeyLabels(svg: string, mapping: Map<string, string>): string {
  let out = svg;
  for (const [alias, original] of mapping) {
    out = out.split(`>${alias}<`).join(`>${escapeXml(original)}<`);
  }
  return out;
}

function quoteBareCjk(segment: string): string {
  let out = '';
  let token = '';
  let tokenHasCjk = false;
  let inQuote = false;
  const flush = () => {
    if (!token) return;
    out += tokenHasCjk ? `"${token}"` : token;
    token = '';
    tokenHasCjk = false;
  };
  for (const ch of segment) {
    if (ch === '"') {
      flush();
      inQuote = !inQuote;
      out += ch;
    } else if (inQuote) {
      out += ch;
    } else if (/[\s,\[\]()]/.test(ch)) {
      flush();
      out += ch;
    } else {
      if (CJK_CHAR.test(ch)) tokenHasCjk = true;
      token += ch;
    }
  }
  flush();
  return out;
}

export async function enhanceMermaid(root: HTMLElement): Promise<void> {
  const blocks = Array.from(root.querySelectorAll<HTMLElement>('pre > code.language-mermaid'));
  if (blocks.length === 0) return;
  try {
    const { default: mermaid } = await import('mermaid');
    const dark = document.documentElement.dataset.theme === 'dark';
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: 'strict',
      theme: dark ? 'dark' : 'default',
      fontFamily: 'var(--font-ui)',
    });
    let idx = 0;
    for (const code of blocks) {
      const pre = code.parentElement;
      if (!pre) continue;
      const id = `mmd-${Date.now()}-${idx++}`;
      try {
        // xychart-beta 的词法器不接受未加引号的中文，渲染前自动补引号；
        // sankey 的 CSV 词法器不支持中文节点名，用 ASCII 别名渲染后再把 SVG 标签替换回原文
        const raw = code.textContent ?? '';
        const sankeyAliases = extractSankeyAliases(raw);
        const source = sankeyAliases ? sankeyAliases.source : quoteCjkInXychart(raw);
        const { svg: svgText } = await mermaid.render(id, source);
        const svg = sankeyAliases ? restoreSankeyLabels(svgText, sankeyAliases.mapping) : svgText;
        const wrap = h('div', { class: 'mermaid-rendered' });
        wrap.innerHTML = svg;
        pre.replaceWith(wrap);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        pre.replaceWith(h('div', { class: 'mermaid-error', text: `Mermaid 渲染失败: ${msg}` }));
      }
    }
  } catch (e) {
    console.warn('mermaid load failed', e);
  }
}

export async function enhanceEmoji(root: HTMLElement): Promise<void> {
  const { emojiMap } = await import('./emojiMap');
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const targets: Text[] = [];
  let node: Node | null;
  while ((node = walker.nextNode())) {
    const text = node.textContent ?? '';
    if (/:[a-z0-9_+\-]+:/i.test(text)) targets.push(node as Text);
  }
  for (const textNode of targets) {
    const replaced = (textNode.textContent ?? '').replace(/:([a-z0-9_+\-]+):/gi, (full, key: string) =>
      emojiMap[key.toLowerCase()] ?? full,
    );
    if (replaced !== textNode.textContent) {
      textNode.textContent = replaced;
    }
  }
}

export async function enhanceWikiLinks(root: HTMLElement): Promise<void> {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const targets: Text[] = [];
  let node: Node | null;
  while ((node = walker.nextNode())) {
    if ((node.textContent ?? '').includes('[[#')) targets.push(node as Text);
  }
  for (const textNode of targets) {
    const text = textNode.textContent ?? '';
    if (!/\[\[#[^\]]+\]\]/.test(text)) continue;
    const frag = document.createDocumentFragment();
    let last = 0;
    const re = /\[\[#([^\]]+)\]\]/g;
    let m: RegExpExecArray | null;
    while ((m = re.exec(text)) !== null) {
      if (m.index > last) frag.append(document.createTextNode(text.slice(last, m.index)));
      frag.append(
        h('a', {
          href: `#${slugify(m[1])}`,
          class: 'wiki-link',
          text: m[1],
        }),
      );
      last = m.index + m[0].length;
    }
    if (last < text.length) frag.append(document.createTextNode(text.slice(last)));
    textNode.replaceWith(frag);
  }
}
