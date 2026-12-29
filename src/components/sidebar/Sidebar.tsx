import {
  Clapperboard, Heart, House, Image, Images, ListMusic, type LucideIcon, Monitor, Plus, RefreshCw, Search, Settings,
} from 'lucide-react';
import type { ReactNode } from 'react';
import { useNowShowing } from '../../hooks/useNowShowing';
import type { Filter } from '../../lib/library';
import { api } from '../../services/api';
import { navigate, run, setState, useApp, useSnapshot } from '../../stores/app';

function Item(props: {
  icon: LucideIcon; label: string; active: boolean; onClick: () => void; nested?: boolean; extra?: ReactNode;
}) {
  const Icon = props.icon;
  return (
    <li className={`relative flex items-center rounded-control ${props.active ? 'bg-subtle' : 'hover:bg-subtle'}`}>
      {props.active && <span className="absolute left-0 h-4 w-[3px] rounded-full bg-accent" />}
      <button type="button" onClick={props.onClick} aria-current={props.active ? 'page' : undefined}
        className={`flex h-9 min-w-0 flex-1 items-center gap-3.5 rounded-control pr-2 ${props.nested ? 'pl-10' : 'pl-3.5'}`}>
        <Icon size={props.nested ? 16 : 18} strokeWidth={1.7} className="shrink-0" />
        <span className="truncate">{props.label}</span>
      </button>
      {props.extra}
    </li>
  );
}

const FILTERS: [Filter, string, LucideIcon][] = [
  ['image', 'Images', Image], ['video', 'Videos', Clapperboard], ['favorites', 'Favourites', Heart],
];

export function Sidebar() {
  const { playlists, settings } = useSnapshot();
  const environment = useApp((s) => s.environment);
  const page = useApp((s) => s.page);
  const filter = useApp((s) => s.filter);
  const query = useApp((s) => s.query);
  const playlistId = useApp((s) => s.playlistId);
  const update = useApp((s) => s.update);
  const { status } = useNowShowing();
  const library = (f: Filter) => navigate('library', { filter: f });
  const create = async () => {
    const id = await run(api.createPlaylist('New playlist'));
    if (id !== undefined) navigate('playlists', { playlistId: id });
  };
  return (
    <aside className="flex w-[268px] shrink-0 flex-col">
      <div data-tauri-drag-region className="flex h-12 items-center gap-3 px-5">
        <img src="/icon.png" alt="" className="pointer-events-none size-[18px]" />
        <span className="pointer-events-none text-[13px]">WPManager</span>
      </div>
      <label className="relative mx-3 mb-2 block">
        <span className="sr-only">Search your wallpapers</span>
        <input type="text" className="field w-full pr-9" placeholder="Search" value={query}
          onChange={(e) => {
            setState({ query: e.target.value });
            if (e.target.value && page !== 'library') library('all');
          }}
          onKeyDown={(e) => e.key === 'Escape' && setState({ query: '' })} />
        <Search size={15} className="pointer-events-none absolute right-3 top-2 text-fg-2" />
      </label>
      <nav aria-label="Main" className="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
        <ul className="space-y-0.5">
          <Item icon={House} label="Home" active={page === 'home'} onClick={() => navigate('home')} />
          <Item icon={Images} label="My Wallpapers"
            active={page === 'library' && (filter === 'all' || filter === 'missing')} onClick={() => library('all')} />
          {FILTERS.map(([f, label, icon]) => (
            <Item key={f} nested icon={icon} label={label} active={page === 'library' && filter === f}
              onClick={() => library(f)} />
          ))}
          <Item icon={ListMusic} label="Playlists" active={page === 'playlists' && playlistId === null}
            onClick={() => navigate('playlists', { playlistId: null })}
            extra={
              <button type="button" className="btn-icon mr-1 !size-7" title="New playlist"
                aria-label="New playlist" onClick={() => void create()}><Plus size={16} /></button>
            } />
          {playlists.map((p) => (
            <Item key={p.id} nested icon={ListMusic} label={p.name}
              active={page === 'playlists' && playlistId === p.id}
              onClick={() => navigate('playlists', { playlistId: p.id })} />
          ))}
          <Item icon={Monitor} label="Displays" active={page === 'displays'} onClick={() => navigate('displays')} />
          <Item icon={Settings} label="Settings" active={page === 'settings'} onClick={() => navigate('settings')} />
        </ul>
      </nav>
      {update.state === 'ready' && (
        <button type="button" className="btn btn-accent mx-3 mb-3" title={`Installs version ${update.version}`}
          onClick={() => void run(api.installUpdate())}>
          <RefreshCw size={15} />Restart to update
        </button>
      )}
      <footer className="caption mx-5 space-y-0.5 border-t border-stroke py-3">
        <p className="truncate text-fg">{status}</p>
        <p>{settings.closeToTray ? 'Closing keeps it in the tray' : 'Closing exits the app'}</p>
        <p>Version {environment?.version ?? '–'}</p>
      </footer>
    </aside>
  );
}
