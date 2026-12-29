import { Search } from 'lucide-react';
import { useState } from 'react';
import { titleOf } from '../../lib/format';
import { selectWallpapers } from '../../lib/library';
import { useSnapshot } from '../../stores/app';
import type { Wallpaper } from '../../types';
import { Dialog } from '../common/controls';
import { Thumb } from '../wallpaper/Thumb';

/** Lets the user choose from the library. With `multiple`, each click toggles an item. */
export function Picker(props: {
  title: string; selected: number[]; multiple?: boolean;
  onPick: (w: Wallpaper) => void; onClose: () => void;
}) {
  const [query, setQuery] = useState('');
  const { wallpapers } = useSnapshot();
  const items = selectWallpapers(wallpapers, 'all', query, 'added').filter((w) => !w.missing);
  return (
    <Dialog wide title={props.title} onClose={props.onClose} actions={
      <button type="button" className="btn" onClick={props.onClose}>{props.multiple ? 'Done' : 'Cancel'}</button>
    }>
      <label className="relative mb-4 block">
        <span className="sr-only">Search</span>
        <input autoFocus className="field w-full pr-8" placeholder="Search" value={query}
          onChange={(e) => setQuery(e.target.value)} />
        <Search size={15} className="absolute right-3 top-2 text-fg-2" />
      </label>
      <div className="grid max-h-[50vh] min-h-40 grid-cols-3 content-start gap-3 overflow-y-auto p-1">
        {items.map((w) => {
          const on = props.selected.includes(w.id);
          return (
            <button key={w.id} type="button" aria-pressed={on} className="rounded-card text-left"
              onClick={() => props.onPick(w)}>
              <Thumb wallpaper={w} className={`aspect-video w-full ${on ? 'outline-2 outline-accent' : ''}`} />
              <span className="caption mt-1 block truncate">{titleOf(w)}</span>
            </button>
          );
        })}
        {items.length === 0 && (
          <p className="col-span-3 py-12 text-center text-fg-2">
            {wallpapers.length ? 'Nothing matches your search.' : 'Your library is empty. Import something first.'}
          </p>
        )}
      </div>
    </Dialog>
  );
}
