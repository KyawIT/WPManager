import { ArrowLeft, FolderOpen, Heart, ListPlus, Search, Trash2 } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { pickReplacement } from '../../hooks/useImport';
import { formatBytes, formatDate, formatDuration, formatResolution, formatType, titleOf } from '../../lib/format';
import { api, fileUrl } from '../../services/api';
import { run, setState } from '../../stores/app';
import type { Wallpaper } from '../../types';
import { addToPlaylistItems, applyOrChoose, showMenu } from './actions';

const close = () => setState({ detailsId: null });

export function Details({ wallpaper: w, active, onRemove }: {
  wallpaper: Wallpaper; active: boolean; onRemove: (w: Wallpaper) => void;
}) {
  const back = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    back.current?.focus({ preventScroll: true });
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !document.querySelector('dialog[open]')) close();
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [w.id]);

  const facts: [string, ReactNode][] = [
    ['Format', formatType(w)],
    ['Resolution', formatResolution(w)],
    ...(w.kind === 'video'
      ? [['Duration', w.duration ? formatDuration(w.duration) : 'Unknown'] as [string, ReactNode]] : []),
    ['File size', formatBytes(w.fileSize)],
    ['Imported', formatDate(w.importedAt)],
  ];
  return (
    <div className="fade mx-auto max-w-[1400px] px-9 pb-12 pt-6">
      <button ref={back} type="button" className="btn-icon -ml-2 mb-3" aria-label="Back" title="Back" onClick={close}>
        <ArrowLeft size={18} />
      </button>
      <Preview key={`${w.id}${w.path}`} wallpaper={w} />
      <div className="mt-6 flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-0">
          <h1 className="page-title truncate" title={w.fileName}>{titleOf(w)}</h1>
          <p className="caption mt-1 select-text break-all">{w.path}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          {w.missing
            ? <button type="button" className="btn btn-accent" onClick={() => void pickReplacement(w.id)}>
                <Search size={16} />Locate file
              </button>
            : <button type="button" className="btn btn-accent min-w-28" onClick={() => applyOrChoose(w)}>
                {active ? 'Apply again' : 'Apply'}
              </button>}
          <button type="button" className="btn" aria-pressed={w.favorite}
            onClick={() => void run(api.setFavorite(w.id, !w.favorite))}>
            <Heart size={16} fill={w.favorite ? 'currentColor' : 'none'} />
            {w.favorite ? 'Favourited' : 'Favourite'}
          </button>
          <button type="button" className="btn" onClick={() => void showMenu(addToPlaylistItems(w))}>
            <ListPlus size={16} />Add to playlist
          </button>
          <button type="button" className="btn" disabled={w.missing} onClick={() => void run(api.reveal(w.id))}>
            <FolderOpen size={16} />Open file location
          </button>
          <button type="button" className="btn" onClick={() => onRemove(w)}><Trash2 size={16} />Remove</button>
        </div>
      </div>
      <dl className="mt-6 grid grid-cols-[repeat(auto-fit,minmax(150px,1fr))] gap-4 border-t border-stroke pt-5">
        {facts.map(([k, v]) => <div key={k}><dt className="caption">{k}</dt><dd>{v}</dd></div>)}
      </dl>
    </div>
  );
}

function Preview({ wallpaper: w }: { wallpaper: Wallpaper }) {
  const [url, setUrl] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!w.missing) void run(api.openPreview(w.id)).then((u) => u && setUrl(u));
  }, [w.id, w.missing]);
  const poster = w.thumbnail ? fileUrl(w.thumbnail) : undefined;
  const size = 'absolute inset-0 size-full object-contain';
  const message = w.missing
    ? 'The original file was moved, renamed or deleted.'
    : failed ? 'The full-size preview cannot be shown.' : null;
  return (
    <div className="media h-[min(56vh,640px)] w-full">
      {poster && <img src={poster} alt="" className={`${size} ${message ? 'opacity-35' : ''}`} />}
      {url && !failed && (w.kind === 'video'
        ? <video src={url} poster={poster} className={size} autoPlay muted loop playsInline
            onError={() => setFailed(true)} />
        : <img src={url} alt={titleOf(w)} className={size} onError={() => setFailed(true)} />)}
      {message && <p role="status" className="absolute inset-0 grid place-items-center">{message}</p>}
    </div>
  );
}
