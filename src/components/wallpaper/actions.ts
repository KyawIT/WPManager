import { Menu, type MenuOptions } from '@tauri-apps/api/menu';
import { pickReplacement } from '../../hooks/useImport';
import { displayNumber } from '../../lib/format';
import { api } from '../../services/api';
import { getState, notify, run, setState } from '../../stores/app';
import type { Wallpaper } from '../../types';

type Items = NonNullable<MenuOptions['items']>;
const separator = { item: 'Separator' } as const;

export async function showMenu(items: Items) {
  const menu = await run(Menu.new({ items }));
  if (menu) await run(menu.popup());
}

function displayItems(w: Wallpaper): Items {
  const monitors = getState().snapshot?.monitors ?? [];
  return [
    ...monitors.map((m) => ({
      text: `Display ${displayNumber(m)} (${m.name})`,
      action: () => void run(api.apply(w.id, m.id)),
    })),
    separator,
    { text: 'All displays', action: () => void run(api.apply(w.id)) },
  ];
}

const needsDisplay = () => {
  const s = getState().snapshot;
  return s?.mode === 'independent' && s.monitors.length > 1;
};

/** Applies directly, or asks for the display first in independent mode. */
export function applyOrChoose(w: Wallpaper) {
  void (needsDisplay() ? showMenu(displayItems(w)) : run(api.apply(w.id)));
}

export function addToPlaylistItems(w: Wallpaper): Items {
  const playlists = getState().snapshot?.playlists ?? [];
  const add = async (id: number, items: number[], name: string) => {
    if ((await run(api.setPlaylistItems(id, [...items, w.id]).then(() => true)))) {
      notify(`Added to ${name}.`);
    }
  };
  return [
    ...playlists.map((p) => ({
      text: p.name, enabled: !p.items.includes(w.id),
      action: () => void add(p.id, p.items, p.name),
    })),
    ...(playlists.length ? [separator] : []),
    {
      text: 'New playlist',
      action: async () => {
        const id = await run(api.createPlaylist('New playlist'));
        if (id !== undefined) await add(id, [], 'New playlist');
      },
    },
  ];
}

export function wallpaperMenu(w: Wallpaper, onRemove: (w: Wallpaper) => void) {
  const apply = needsDisplay()
    ? { text: 'Apply to', items: displayItems(w), enabled: !w.missing }
    : { text: 'Apply', enabled: !w.missing, action: () => void run(api.apply(w.id)) };
  return showMenu([
    apply,
    { text: 'Details', action: () => setState({ detailsId: w.id }) },
    separator,
    { text: w.favorite ? 'Remove from favourites' : 'Add to favourites',
      action: () => void run(api.setFavorite(w.id, !w.favorite)) },
    { text: 'Add to playlist', items: addToPlaylistItems(w) },
    separator,
    w.missing
      ? { text: 'Locate file…', action: () => void pickReplacement(w.id) }
      : { text: 'Open file location', action: () => void run(api.reveal(w.id)) },
    { text: 'Remove from library', action: () => onRemove(w) },
  ]);
}
