import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import type {
  Environment, FitMode, ImportReport, Settings, Snapshot, UpdateStatus, WallpaperMode,
} from '../types';

/** Typed access to the Rust backend, which owns all state. */
export const api = {
  environment: () => invoke<Environment>('get_environment'),
  snapshot: () => invoke<Snapshot>('get_snapshot'),
  importFiles: (paths: string[]) => invoke<ImportReport>('import_files', { paths }),
  remove: (ids: number[]) => invoke<void>('remove_wallpapers', { ids }),
  setFavorite: (id: number, favorite: boolean) => invoke<void>('set_favorite', { id, favorite }),
  relocate: (id: number, path: string) => invoke<void>('relocate_wallpaper', { id, path }),
  reveal: (id: number) => invoke<void>('reveal_wallpaper', { id }),
  revealDatabase: () => invoke<void>('reveal_database'),
  openPreview: async (id: number) => convertFileSrc(await invoke<string>('open_preview', { id })),
  apply: (id: number, monitorId: string | null = null, fit: FitMode | null = null) =>
    invoke<void>('apply_wallpaper', { id, monitorId, fit }),
  restore: () => invoke<void>('restore_wallpaper'),
  setFit: (monitorId: string | null, fit: FitMode) => invoke<void>('set_fit', { monitorId, fit }),
  setMode: (mode: WallpaperMode) => invoke<void>('set_mode', { mode }),
  setPaused: (paused: boolean) => invoke<void>('set_paused', { paused }),
  next: () => invoke<void>('next_wallpaper'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  createPlaylist: (name: string) => invoke<number>('create_playlist', { name }),
  updatePlaylist: (id: number, name: string, intervalMinutes: number, shuffle: boolean) =>
    invoke<void>('update_playlist', { id, name, intervalMinutes, shuffle }),
  setPlaylistItems: (id: number, items: number[]) =>
    invoke<void>('set_playlist_items', { id, items }),
  deletePlaylist: (id: number) => invoke<void>('delete_playlist', { id }),
  startPlaylist: (id: number, monitorId: string | null) =>
    invoke<void>('start_playlist', { id, monitorId }),
  stopPlaylist: () => invoke<void>('stop_playlist'),
  cacheSize: () => invoke<number>('get_cache_size'),
  cleanCache: () => invoke<number>('clean_cache'),
  updateStatus: () => invoke<UpdateStatus>('get_update_status'),
  checkForUpdate: () => invoke<void>('check_for_update'),
  installUpdate: () => invoke<void>('install_update'),
};

export const fileUrl = (path: string) => convertFileSrc(path);
