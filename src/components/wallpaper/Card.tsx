import { Check, Ellipsis, Film, Heart, Image } from 'lucide-react';
import { formatBytes, formatDate, formatDuration, formatResolution, formatType, titleOf } from '../../lib/format';
import { api } from '../../services/api';
import { run, setState } from '../../stores/app';
import type { Wallpaper } from '../../types';
import { applyOrChoose, wallpaperMenu } from './actions';
import { Thumb } from './Thumb';

interface Props {
  wallpaper: Wallpaper;
  active: boolean;
  onRemove: (w: Wallpaper) => void;
}

const open = (w: Wallpaper) => setState({ detailsId: w.id });
const describe = (w: Wallpaper, active: boolean) =>
  `${titleOf(w)}, ${w.kind}${active ? ', active' : ''}${w.missing ? ', file missing' : ''}`;

export function Card({ wallpaper: w, active, onRemove }: Props) {
  const menu = () => void wallpaperMenu(w, onRemove);
  return (
    <article className="group relative [content-visibility:auto] [contain-intrinsic-size:auto_190px]"
      onContextMenu={(e) => { e.preventDefault(); menu(); }}>
      <button type="button" aria-label={describe(w, active)} onClick={() => open(w)}
        className="block w-full rounded-card text-left">
        <Thumb wallpaper={w}
          className={`aspect-video w-full ${active ? 'outline-2 -outline-offset-2 outline-accent' : ''}`} />
        <span className="mt-2 block truncate pr-7">{titleOf(w)}</span>
        <span className="caption flex items-center gap-1.5">
          {w.kind === 'video' ? <Film size={12} /> : <Image size={12} />}
          {w.missing ? <span className="text-danger">File not found</span>
            : w.kind === 'video' && w.duration ? formatDuration(w.duration) : formatResolution(w)}
        </span>
      </button>
      {active && (
        <span title="Active wallpaper"
          className="absolute left-2 top-2 grid size-5 place-items-center rounded-full bg-accent text-on-accent">
          <Check size={13} strokeWidth={3} />
        </span>
      )}
      <button type="button" aria-pressed={w.favorite}
        aria-label={w.favorite ? 'Remove from favourites' : 'Add to favourites'}
        title={w.favorite ? 'Remove from favourites' : 'Add to favourites'}
        onClick={() => void run(api.setFavorite(w.id, !w.favorite))}
        className={`absolute right-2 top-2 grid size-7 place-items-center rounded-full bg-black/55 text-white hover:bg-black/75 focus-visible:opacity-100 group-hover:opacity-100 ${w.favorite ? '' : 'opacity-0'}`}>
        <Heart size={14} fill={w.favorite ? 'currentColor' : 'none'} />
      </button>
      <button type="button" aria-label="More options" title="More options" onClick={menu}
        className="btn-icon absolute bottom-1 right-0 !size-7 opacity-0 focus-visible:opacity-100 group-hover:opacity-100">
        <Ellipsis size={16} />
      </button>
    </article>
  );
}

export function Row({ wallpaper: w, active, onRemove }: Props) {
  const menu = () => void wallpaperMenu(w, onRemove);
  return (
    <div className="flex items-center gap-1 rounded-control pr-2 odd:bg-card hover:bg-card-hover [content-visibility:auto] [contain-intrinsic-size:auto_56px]"
      onContextMenu={(e) => { e.preventDefault(); menu(); }}>
      <button type="button" aria-label={describe(w, active)} onClick={() => open(w)}
        onDoubleClick={() => !w.missing && applyOrChoose(w)}
        className="grid min-w-0 flex-1 grid-cols-[72px_minmax(0,1fr)_110px_90px_110px] items-center gap-4 rounded-control p-2 text-left">
        <Thumb wallpaper={w} className="h-10 !rounded-control" />
        <span className="flex min-w-0 items-center gap-2">
          <span className="truncate">{titleOf(w)}</span>
          {active && <Check size={15} className="shrink-0 text-accent" aria-hidden />}
        </span>
        <span className="caption">{w.missing
          ? <span className="text-danger">File not found</span> : formatResolution(w)}</span>
        <span className="caption">{formatType(w)}{w.duration ? ` · ${formatDuration(w.duration)}` : ''}</span>
        <span className="caption">{formatBytes(w.fileSize)} · {formatDate(w.importedAt)}</span>
      </button>
      <button type="button" className={`btn-icon ${w.favorite ? '!text-accent' : ''}`}
        aria-pressed={w.favorite} aria-label="Favourite" title="Favourite"
        onClick={() => void run(api.setFavorite(w.id, !w.favorite))}>
        <Heart size={16} fill={w.favorite ? 'currentColor' : 'none'} />
      </button>
      <button type="button" className="btn-icon" aria-label="More options" title="More options" onClick={menu}>
        <Ellipsis size={16} />
      </button>
    </div>
  );
}
