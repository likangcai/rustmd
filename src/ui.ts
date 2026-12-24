export type AttrValue = string | number | boolean | undefined | null | ((e: any) => any);

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Record<string, AttrValue> = {},
  ...children: (Node | string | null | undefined | false)[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === null || v === false) continue;
    if (k === 'class') el.className = String(v);
    else if (k === 'text') el.textContent = String(v);
    else if (k === 'html') el.innerHTML = String(v);
    else if (k.startsWith('on') && typeof v === 'function') {
      el.addEventListener(k.slice(2).toLowerCase(), v as EventListener);
    } else if (v === true) el.setAttribute(k, '');
    else el.setAttribute(k, String(v));
  }
  for (const child of children) {
    if (child === null || child === undefined || child === false) continue;
    el.append(typeof child === 'string' ? document.createTextNode(child) : child);
  }
  return el;
}

export function clear(el: HTMLElement) {
  el.replaceChildren();
}

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function formatTime(ts: number): string {
  const d = new Date(ts * 1000);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function elideMiddle(text: string, max = 64): string {
  if (text.length <= max) return text;
  const head = Math.ceil((max - 1) / 2);
  const tail = Math.floor((max - 1) / 2);
  return `${text.slice(0, head)}…${text.slice(-tail)}`;
}

export function toast(message: string, kind: 'info' | 'success' | 'error' = 'info', timeout = 3600) {
  let host = document.querySelector<HTMLElement>('.toast-host');
  if (!host) {
    host = h('div', { class: 'toast-host' });
    document.body.append(host);
  }
  const node = h('div', { class: `toast ${kind}`, text: message });
  host.append(node);
  setTimeout(() => node.remove(), timeout);
}

export interface DialogChoice {
  label: string;
  value: string;
  primary?: boolean;
  danger?: boolean;
}

export function showDialog(
  title: string,
  message: string,
  choices: DialogChoice[],
): Promise<string> {
  return new Promise((resolve) => {
    const backdrop = h('div', { class: 'dialog-backdrop' });
    const actions = h('div', { class: 'dialog-actions' });
    const close = (value: string) => {
      backdrop.remove();
      resolve(value);
    };
    for (const c of choices) {
      actions.append(
        h(
          'button',
          {
            class: `btn ${c.primary ? 'primary' : c.danger ? 'danger' : ''}`,
            text: c.label,
            onclick: () => close(c.value),
          },
        ),
      );
    }
    const dialog = h(
      'div',
      { class: 'dialog' },
      h('h3', { text: title }),
      h('p', { text: message }),
      actions,
    );
    backdrop.append(dialog);
    backdrop.addEventListener('click', (e) => {
      if (e.target === backdrop) close(choices[choices.length - 1]?.value ?? 'cancel');
    });
    document.body.append(backdrop);
  });
}

/** 应用内输入对话框：替代 window.prompt，支持回车确认、Esc 取消。返回 null 表示取消。 */
export function showInputDialog(
  title: string,
  message: string,
  placeholder = '',
  confirmLabel = '确定',
): Promise<string | null> {
  return new Promise((resolve) => {
    let settled = false;
    const close = (value: string | null) => {
      if (settled) return;
      settled = true;
      backdrop.remove();
      document.removeEventListener('keydown', onKey);
      resolve(value);
    };
    const input = h('input', {
      class: 'input',
      type: 'text',
      placeholder,
      style: 'width:100%',
    }) as HTMLInputElement;
    const confirm = () => {
      const v = input.value.trim();
      close(v || null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Enter') confirm();
      else if (e.key === 'Escape') close(null);
    };
    const actions = h(
      'div',
      { class: 'dialog-actions' },
      h('button', { class: 'btn primary', text: confirmLabel, onclick: confirm }),
      h('button', { class: 'btn', text: '取消', onclick: () => close(null) }),
    );
    const dialog = h(
      'div',
      { class: 'dialog' },
      h('h3', { text: title }),
      h('p', { text: message }),
      input,
      actions,
    );
    const backdrop = h('div', { class: 'dialog-backdrop' });
    backdrop.append(dialog);
    backdrop.addEventListener('click', (e) => {
      if (e.target === backdrop) close(null);
    });
    document.addEventListener('keydown', onKey);
    document.body.append(backdrop);
    // 弹出即聚焦，方便直接粘贴地址
    queueMicrotask(() => input.focus());
  });
}

export async function pickFiles(
  multiple = true,
  filters?: { name: string; extensions: string[] }[],
): Promise<string[]> {
  const { open } = await import('@tauri-apps/plugin-dialog');
  const result = await open({ multiple, filters, directory: false });
  if (!result) return [];
  return Array.isArray(result) ? result : [result];
}

export async function pickDirectory(): Promise<string | null> {
  const { open } = await import('@tauri-apps/plugin-dialog');
  const result = await open({ directory: true, multiple: false });
  return typeof result === 'string' ? result : null;
}

export async function pickSavePath(defaultName?: string, filters?: { name: string; extensions: string[] }[]): Promise<string | null> {
  const { save } = await import('@tauri-apps/plugin-dialog');
  const result = await save({ defaultPath: defaultName, filters });
  return result || null;
}
