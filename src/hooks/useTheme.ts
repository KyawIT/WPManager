import { useEffect } from 'react';
import { textOn } from '../lib/color';
import { useApp } from '../stores/app';

/** Applies theme and accent colour to the document. */
export function useTheme() {
  const settings = useApp((s) => s.snapshot?.settings);
  const env = useApp((s) => s.environment);
  const theme = settings?.theme ?? 'dark';
  const accent = settings?.accent ?? 'system';
  useEffect(() => {
    const media = window.matchMedia('(prefers-color-scheme: light)');
    const apply = () => {
      const light = theme === 'light' || (theme === 'system' && media.matches);
      const root = document.documentElement;
      root.dataset.theme = light ? 'light' : 'dark';
      const system = light ? env?.accentOnLight : env?.accentOnDark;
      const color = accent === 'system' ? (system ?? (light ? '#005fb8' : '#60cdff')) : accent;
      root.style.setProperty('--accent', color);
      root.style.setProperty('--on-accent', textOn(color));
    };
    apply();
    media.addEventListener('change', apply);
    return () => media.removeEventListener('change', apply);
  }, [theme, accent, env]);
}
