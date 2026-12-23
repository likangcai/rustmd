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
        const { svg } = await mermaid.render(id, code.textContent ?? '');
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
