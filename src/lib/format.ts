import type { Monitor, PauseReason, Wallpaper } from '../types';

export function formatBytes(bytes: number): string {
  const units = ['B', 'KB', 'MB', 'GB'];
  let i = 0;
  let v = bytes;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${i === 0 || v >= 100 ? Math.round(v) : v.toFixed(1)} ${units[i]}`;
}

export function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, '0');
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${s}` : `${m}:${s}`;
}

export const formatDate = (unix: number) =>
  new Date(unix * 1000).toLocaleDateString(undefined, { dateStyle: 'medium' });

export const formatResolution = (w: { width: number | null; height: number | null }) =>
  w.width && w.height ? `${w.width} × ${w.height}` : 'Unknown';

export const formatType = (w: Wallpaper) =>
  (w.fileName.split('.').pop() ?? '').toUpperCase() || (w.kind === 'video' ? 'Video' : 'Image');

export const titleOf = (w: Wallpaper) => w.fileName.replace(/\.[^.]+$/, '');

export function formatInterval(minutes: number): string {
  if (minutes === 0) return 'Only manually';
  if (minutes % 1440 === 0) return minutes === 1440 ? 'Every day' : `Every ${minutes / 1440} days`;
  if (minutes % 60 === 0) return minutes === 60 ? 'Every hour' : `Every ${minutes / 60} hours`;
  return minutes === 1 ? 'Every minute' : `Every ${minutes} minutes`;
}

/** The number Windows Settings shows for a display. */
export const displayNumber = (m: Monitor) => m.gdiName.replace(/\D/g, '') || '?';

const reasons: Record<PauseReason, string> = {
  user: 'Paused',
  locked: 'Paused while locked',
  suspended: 'Paused during sleep',
  display_off: 'Paused while the display is off',
  battery: 'Paused on battery',
  fullscreen: 'Paused behind a fullscreen app',
};
export const describeReason = (r: PauseReason) => reasons[r];
