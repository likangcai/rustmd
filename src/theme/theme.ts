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
