import type { ThemeMode, UiFontScale } from '../types';

const scales: Record<UiFontScale, number> = {
  small: 0.88,
  normal: 1,
  large: 1.12,
  xlarge: 1.25,
  xxlarge: 1.4,
};

let systemDark = window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? false;

export function applyTheme(theme: ThemeMode, scale: UiFontScale) {
  const effective = theme === 'system' ? (systemDark ? 'dark' : 'light') : theme;
  document.documentElement.dataset.theme = effective;
  document.documentElement.dataset.fontScale = scale;
  document.documentElement.style.setProperty('--ui-font-scale', String(scales[scale] ?? 1));
  document.documentElement.style.colorScheme = effective;
}

export function watchSystemTheme(onChange: () => void) {
  const mq = window.matchMedia?.('(prefers-color-scheme: dark)');
  if (mq) {
    mq.addEventListener('change', (e) => {
      systemDark = e.matches;
      onChange();
    });
  }
}

/** 当前实际生效的主题（跟随系统时取系统主题）。 */
export function isEffectiveDark(theme: ThemeMode): boolean {
  return theme === 'dark' || (theme === 'system' && systemDark);
}
