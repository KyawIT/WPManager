import { ArrowDown, ArrowLeft, ArrowUp, ListMusic, Play, Plus, Square, Trash2, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Confirm, Empty, Page, Select, Toggle } from '../components/common/controls';
import { Picker } from '../components/displays/Picker';
import { showMenu } from '../components/wallpaper/actions';
import { Thumb } from '../components/wallpaper/Thumb';
import { displayNumber, formatInterval, formatResolution, titleOf } from '../lib/format';
import { api } from '../services/api';
import { navigate, run, setState, useApp, useSnapshot } from '../stores/app';
import type { Playlist, Wallpaper } from '../types';

const INTERVALS = [0, 1, 5, 10, 15, 30, 60, 180, 360, 720, 1440];

const open = (id: number | null) => navigate('playlists', { playlistId: id });
async function create() {
  const id = await run(api.createPlaylist('New playlist'));
  if (id !== undefined) open(id);
}

export function Playlists() {
  const { playlists } = useSnapshot();
  const id = useApp((s) => s.playlistId);
  const current = playlists.find((p) => p.id === id);
  if (current) return <Editor key={current.id} playlist={current} />;
  const button = (
    <button type="button" className="btn btn-accent" onClick={() => void create()}>
      <Plus size={16} />New playlist
    </button>
  );
  return (
    <Page title="Playlists" actions={playlists.length > 0 && button}>
      {playlists.length === 0
        ? <Empty icon={<ListMusic size={44} strokeWidth={1.3} />} title="No playlists yet"
            text="Group wallpapers and let them change automatically." action={button} />
        : <div className="grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-6">
            {playlists.map((p) => <Cover key={p.id} playlist={p} />)}
          </div>}
    </Page>
  );
}

function usePlaylistItems(p: Playlist): Wallpaper[] {
  const { wallpapers } = useSnapshot();
  return p.items.flatMap((id) => wallpapers.find((w) => w.id === id) ?? []);
}

function Cover({ playlist: p }: { playlist: Playlist }) {
  const items = usePlaylistItems(p);
  const playing = useSnapshot().activePlaylist?.playlistId === p.id;
  return (
    <button type="button" className="rounded-card text-left" onClick={() => open(p.id)}>
      <span className="media grid aspect-square grid-cols-2 grid-rows-2">
        {items.length === 0
          ? <ListMusic size={44} strokeWidth={1.2} className="col-span-2 row-span-2 m-auto text-fg-3" />
          : items.slice(0, items.length < 4 ? 1 : 4).map((w) => (
              <Thumb key={w.id} wallpaper={w}
                className={`size-full !rounded-none ${items.length < 4 ? 'col-span-2 row-span-2' : ''}`} />
            ))}
      </span>
      <span className="mt-2 block truncate">{p.name}</span>
      <span className="caption block">
        {playing ? <span className="text-accent">Active</span> : `${items.length} ${items.length === 1 ? 'item' : 'items'}`}
        {' · '}{formatInterval(p.intervalMinutes)}
      </span>
    </button>
  );
}

function Editor({ playlist: p }: { playlist: Playlist }) {
  const s = useSnapshot();
  const items = usePlaylistItems(p);
  const [name, setName] = useState(p.name);
  const [picking, setPicking] = useState(false);
  const [deleting, setDeleting] = useState(false);
  useEffect(() => setName(p.name), [p.name]);
  const active = s.activePlaylist?.playlistId === p.id ? s.activePlaylist : null;
  const save = (patch: Partial<Playlist>) => {
    const n = { ...p, ...patch };
    return run(api.updatePlaylist(p.id, n.name, n.intervalMinutes, n.shuffle));
  };
  const setItems = (ids: number[]) => void run(api.setPlaylistItems(p.id, ids));
  const move = (i: number, by: number) => {
    const ids = [...p.items];
    const [x] = ids.splice(i, 1);
    if (x !== undefined) ids.splice(i + by, 0, x);
    setItems(ids);
  };
  const start = () => {
    if (s.mode !== 'independent' || s.monitors.length < 2) return void run(api.startPlaylist(p.id, null));
    void showMenu([
      ...s.monitors.map((m) => ({
        text: `Display ${displayNumber(m)} (${m.name})`, action: () => void run(api.startPlaylist(p.id, m.id)),
      })),
      { item: 'Separator' as const },
      { text: 'All displays', action: () => void run(api.startPlaylist(p.id, null)) },
    ]);
  };
  const commitName = () => {
    if (!name.trim()) setName(p.name);
    else if (name.trim() !== p.name) void save({ name: name.trim() });
  };
  return (
    <div className="fade mx-auto max-w-[1100px] px-9 pb-12 pt-6">
      <button type="button" className="btn-icon -ml-2 mb-3" aria-label="All playlists" title="All playlists"
        onClick={() => open(null)}><ArrowLeft size={18} /></button>
      <div className="flex flex-wrap items-center gap-3">
        <input aria-label="Playlist name" maxLength={80} value={name} onChange={(e) => setName(e.target.value)}
          onBlur={commitName} onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
          className="page-title min-w-0 flex-1 select-text rounded-control bg-transparent px-1 hover:bg-subtle" />
        {active
          ? <button type="button" className="btn" onClick={() => void run(api.stopPlaylist())}><Square size={14} />Stop</button>
          : <button type="button" className="btn btn-accent" disabled={items.length === 0} onClick={start}>
              <Play size={15} fill="currentColor" />Start</button>}
        <button type="button" className="btn" onClick={() => setPicking(true)}><Plus size={16} />Add wallpapers</button>
        <button type="button" className="btn-icon" title="Delete playlist" aria-label="Delete playlist"
          onClick={() => setDeleting(true)}><Trash2 size={17} /></button>
      </div>
      <div className="mt-5 flex flex-wrap items-center gap-x-8 gap-y-3 rounded-card border border-stroke bg-card p-4">
        <label className="flex items-center gap-3">Change wallpaper
          <Select label="Interval" value={p.intervalMinutes} className="w-44"
            options={INTERVALS.map((v) => ({ value: v, label: formatInterval(v) }))}
            onChange={(v) => void save({ intervalMinutes: v })} /></label>
        <span className="flex items-center gap-3">Shuffle
          <Toggle label="Shuffle" checked={p.shuffle} onChange={(v) => void save({ shuffle: v })} /></span>
      </div>
      <ol className="mt-5">
        {items.map((w, i) => (
          <li key={w.id} className="flex items-center gap-4 rounded-control p-2 odd:bg-card hover:bg-card-hover">
            <span className="caption w-6 text-right">{i + 1}</span>
            <button type="button" className="flex min-w-0 flex-1 items-center gap-4 rounded-control text-left"
              onClick={() => setState({ detailsId: w.id })}>
              <Thumb wallpaper={w} className="h-10 w-[71px] shrink-0 !rounded-control" />
              <span className={`truncate ${active?.current === w.id ? 'font-semibold text-accent' : ''}`}>{titleOf(w)}</span>
              <span className="caption ml-auto">{w.missing ? 'File not found' : formatResolution(w)}</span>
            </button>
            <button type="button" className="btn-icon" disabled={i === 0} title="Move up"
              aria-label={`Move ${titleOf(w)} up`} onClick={() => move(i, -1)}><ArrowUp size={16} /></button>
            <button type="button" className="btn-icon" disabled={i === items.length - 1} title="Move down"
              aria-label={`Move ${titleOf(w)} down`} onClick={() => move(i, 1)}><ArrowDown size={16} /></button>
            <button type="button" className="btn-icon" title="Remove from playlist"
              aria-label={`Remove ${titleOf(w)} from playlist`}
              onClick={() => setItems(p.items.filter((x) => x !== w.id))}><X size={16} /></button>
          </li>
        ))}
      </ol>
      {items.length === 0 && (
        <Empty icon={<ListMusic size={40} strokeWidth={1.3} />} title="This playlist is empty"
          text="Add wallpapers from your library to get started." />
      )}
      {picking && (
        <Picker multiple title={`Add to ${p.name}`} selected={p.items} onClose={() => setPicking(false)}
          onPick={(w) => setItems(p.items.includes(w.id) ? p.items.filter((x) => x !== w.id) : [...p.items, w.id])} />
      )}
      {deleting && (
        <Confirm title="Delete playlist?" text={`“${p.name}” is deleted. The wallpapers stay in your library.`}
          action="Delete" onClose={() => setDeleting(false)}
          onConfirm={() => void run(api.deletePlaylist(p.id)).then(() => open(null))} />
      )}
    </div>
  );
}
