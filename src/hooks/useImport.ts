import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open } from '@tauri-apps/plugin-dialog';
import { useEffect, useState } from 'react';
import { api } from '../services/api';
import { getState, navigate, notify, run, setState } from '../stores/app';

export async function importPaths(paths: string[]) {
  if (paths.length === 0) return;
  const report = await run(api.importFiles(paths));
  setState({ importing: null });
  if (!report) return;
  const parts = [];
  if (report.added.length) parts.push(`${report.added.length} added to your library`);
  if (report.duplicates) parts.push(`${report.duplicates} already in your library`);
  if (parts.length) notify(parts.join(', ') + '.');
  if (report.failed.length) {
    const shown = report.failed.slice(0, 3).map((f) => `${f.file}: ${f.reason}`);
    const more = report.failed.length - shown.length;
    notify([...shown, ...(more > 0 ? [`and ${more} more`] : [])].join('\n'), 'error');
  } else if (!parts.length) {
    notify('No supported images or videos were found.');
  }
}

function filters() {
  const env = getState().environment;
  const [images, videos] = [env?.imageExtensions ?? [], env?.videoExtensions ?? []];
  return [
    { name: 'Images and videos', extensions: [...images, ...videos] },
    { name: 'Images', extensions: images },
    { name: 'Videos', extensions: videos },
  ];
}

/** Native file picker, then import. */
export async function pickAndImport() {
  const picked = await run(open({ multiple: true, title: 'Import wallpapers', filters: filters() }));
  if (picked) await importPaths(picked);
}

export async function pickReplacement(id: number) {
  const path = await run(open({ title: 'Locate the file', filters: filters() }));
  if (path) await run(api.relocate(id, path));
}

/** Files dropped anywhere on the window are imported. Returns whether a drag is in progress. */
export function useFileDrop(): boolean {
  const [over, setOver] = useState(false);
  useEffect(() => {
    const off = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === 'enter') setOver(payload.paths.length > 0);
      if (payload.type === 'leave') setOver(false);
      if (payload.type === 'drop') {
        setOver(false);
        if (payload.paths.length) {
          navigate('library');
          void importPaths(payload.paths);
        }
      }
    });
    return () => void off.then((f) => f());
  }, []);
  return over;
}
