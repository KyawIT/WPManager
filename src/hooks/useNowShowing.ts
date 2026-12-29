import { describeReason } from '../lib/format';
import { useSnapshot } from '../stores/app';
import { ALL_MONITORS, type Snapshot, type Wallpaper } from '../types';

export function wallpaperOn(s: Snapshot, monitorId: string): Wallpaper | null {
  const a = s.assignments[s.mode === 'independent' ? monitorId : ALL_MONITORS];
  return s.wallpapers.find((w) => w.id === a?.wallpaperId) ?? null;
}

/** One sentence about the state of a display (or of the span surface). */
export function describeSurface(s: Snapshot, key: string, w: Wallpaper | null): string {
  if (!w) return 'No wallpaper assigned';
  if (w.missing) return 'File not found';
  if (!s.applied) return 'Not applied';
  if (w.kind === 'image') return 'Image';
  const surface = s.engine.surfaces.find((x) => x.key === key);
  if (s.engine.error) return 'Showing a still image';
  if (!surface) return 'Starting…';
  if (surface.error) return surface.error;
  if (surface.state === 'loading') return 'Loading…';
  const [reason] = surface.reasons;
  return reason ? describeReason(reason) : 'Playing';
}

/** The wallpaper of the primary display, which stands for "the current wallpaper". */
export function useNowShowing() {
  const s = useSnapshot();
  const monitor = s.monitors.find((m) => m.primary) ?? s.monitors[0];
  const primary = monitor ? wallpaperOn(s, monitor.id) : null;
  const status = monitor
    ? describeSurface(s, s.mode === 'span' ? ALL_MONITORS : monitor.id, primary)
    : 'No display connected';
  return { primary, status };
}
