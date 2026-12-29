export type FitMode = 'fill' | 'fit' | 'stretch' | 'center';
export type WallpaperMode = 'sync' | 'independent' | 'span';
export type MediaKind = 'image' | 'video';
export type Theme = 'dark' | 'light' | 'system';
export type PauseReason = 'user' | 'locked' | 'suspended' | 'display_off' | 'battery' | 'fullscreen';

/** Assignment key used by sync and span. */
export const ALL_MONITORS = '*';

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Monitor {
  id: string;
  name: string;
  gdiName: string;
  rect: Rect;
  primary: boolean;
  dpi: number;
  orientation: 'landscape' | 'portrait' | 'landscapeFlipped' | 'portraitFlipped';
  refreshHz: number;
}

export interface Wallpaper {
  id: number;
  path: string;
  kind: MediaKind;
  fileName: string;
  width: number | null;
  height: number | null;
  duration: number | null;
  fileSize: number;
  thumbnail: string | null;
  favorite: boolean;
  importedAt: number;
  lastUsedAt: number | null;
  missing: boolean;
}

export interface Assignment {
  wallpaperId: number;
  fit: FitMode;
}

export interface Playlist {
  id: number;
  name: string;
  intervalMinutes: number;
  shuffle: boolean;
  items: number[];
}

export interface ActivePlaylist {
  playlistId: number;
  monitorId: string | null;
  current: number | null;
  changedAt: number;
}

export interface SurfaceStatus {
  key: string;
  state: 'loading' | 'playing' | 'paused' | 'error';
  reasons: PauseReason[];
  error: string | null;
}

export interface EngineStatus {
  layout: 'raised' | 'classic' | null;
  error: string | null;
  userPaused: boolean;
  surfaces: SurfaceStatus[];
}

export interface Settings {
  startWithWindows: boolean;
  closeToTray: boolean;
  launchMinimized: boolean;
  restoreOnLaunch: boolean;
  pauseOnFullscreen: boolean;
  pauseOnBattery: boolean;
  hardwareAcceleration: boolean;
  theme: Theme;
  accent: string;
  loopVideo: boolean;
  muted: boolean;
  volume: number;
  resumeAfterSleep: boolean;
  autoUpdate: boolean;
}

export interface Snapshot {
  settings: Settings;
  mode: WallpaperMode;
  assignments: Record<string, Assignment>;
  monitors: Monitor[];
  disconnected: { id: string; name: string }[];
  wallpapers: Wallpaper[];
  playlists: Playlist[];
  activePlaylist: ActivePlaylist | null;
  engine: EngineStatus;
  applied: boolean;
  error: string | null;
}

export interface Environment {
  version: string;
  dataDir: string;
  database: string;
  thumbnails: string;
  accentOnDark: string | null;
  accentOnLight: string | null;
  imageExtensions: string[];
  videoExtensions: string[];
}

export type UpdateStatus =
  | { state: 'idle' | 'unavailable' | 'checking' | 'current' }
  | { state: 'downloading'; version: string; percent: number | null }
  | { state: 'ready'; version: string }
  | { state: 'failed'; message: string };

export interface ImportReport {
  added: number[];
  duplicates: number;
  failed: { file: string; reason: string }[];
}
