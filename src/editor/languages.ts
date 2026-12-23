import { LanguageDescription } from '@codemirror/language';

/// Common code block languages, loaded on demand to keep the initial bundle small.
export const commonLanguages = [
  LanguageDescription.of({
    name: 'JavaScript',
    alias: ['js', 'jsx', 'mjs', 'cjs'],
    load: async () => (await import('@codemirror/lang-javascript')).javascript(),
  }),
  LanguageDescription.of({
    name: 'TypeScript',
    alias: ['ts', 'tsx'],
    load: async () => (await import('@codemirror/lang-javascript')).javascript({ typescript: true }),
  }),
  LanguageDescription.of({
    name: 'Rust',
    alias: ['rs'],
    load: async () => (await import('@codemirror/lang-rust')).rust(),
  }),
  LanguageDescription.of({
    name: 'Python',
    alias: ['py'],
    load: async () => (await import('@codemirror/lang-python')).python(),
  }),
  LanguageDescription.of({
    name: 'JSON',
    alias: ['jsonc'],
    load: async () => (await import('@codemirror/lang-json')).json(),
  }),
  LanguageDescription.of({
    name: 'HTML',
    alias: ['htm'],
    load: async () => (await import('@codemirror/lang-html')).html(),
  }),
  LanguageDescription.of({
    name: 'CSS',
    alias: ['scss'],
    load: async () => (await import('@codemirror/lang-css')).css(),
  }),
  LanguageDescription.of({
    name: 'SQL',
    alias: [],
    load: async () => (await import('@codemirror/lang-sql')).sql(),
  }),
  LanguageDescription.of({
    name: 'XML',
    alias: ['svg'],
    load: async () => (await import('@codemirror/lang-xml')).xml(),
  }),
  LanguageDescription.of({
    name: 'YAML',
    alias: ['yml'],
    load: async () => (await import('@codemirror/lang-yaml')).yaml(),
  }),
  LanguageDescription.of({
    name: 'C++',
    alias: ['c', 'cpp', 'cc', 'h'],
    load: async () => (await import('@codemirror/lang-cpp')).cpp(),
  }),
  LanguageDescription.of({
    name: 'Java',
    alias: [],
    load: async () => (await import('@codemirror/lang-java')).java(),
  }),
  LanguageDescription.of({
    name: 'Go',
    alias: [],
    load: async () => (await import('@codemirror/lang-go')).go(),
  }),
];

/** 按文件扩展名匹配语言描述（用于源码模式打开非 Markdown 文件）。 */
export function languageForExt(ext: string | null | undefined): LanguageDescription | null {
  if (!ext) return null;
  const e = ext.toLowerCase().replace(/^\./, '');
  for (const desc of commonLanguages) {
    if (desc.name.toLowerCase() === e) return desc;
    if (desc.alias?.some((a) => a.toLowerCase() === e)) return desc;
  }
  return null;
}
