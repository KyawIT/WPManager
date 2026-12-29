import { ChevronRight, ImagePlus, Pause, Play, SkipForward } from 'lucide-react';
import type { ReactNode } from 'react';
import { Empty, Page } from '../components/common/controls';
import { MonitorMap } from '../components/displays/MonitorMap';
import { Card } from '../components/wallpaper/Card';
import { Thumb } from '../components/wallpaper/Thumb';
import { useNowShowing } from '../hooks/useNowShowing';
import { pickAndImport } from '../hooks/useImport';
import { titleOf } from '../lib/format';
import { selectWallpapers } from '../lib/library';
import { api } from '../services/api';
import { navigate, run, setState, useSnapshot } from '../stores/app';
import type { Wallpaper } from '../types';

const MODES = { sync: 'Synchronised', independent: 'Independent', span: 'Spanned' };

export function Home({ onRemove }: { onRemove: (w: Wallpaper) => void }) {
  const s = useSnapshot();
  const { primary, status } = useNowShowing();
  if (s.wallpapers.length === 0) {
    return (
      <Page title="Home">
        <Empty icon={<ImagePlus size={44} strokeWidth={1.3} />} title="Add your first wallpaper"
          text="Import images and videos, or drop them anywhere in this window. Your files stay where they are."
          action={<button type="button" className="btn btn-accent" onClick={() => void pickAndImport()}>Import media</button>} />
      </Page>
    );
  }
  const recent = selectWallpapers(s.wallpapers, 'all', '', 'used').filter((w) => w.lastUsedAt).slice(0, 6);
  const added = selectWallpapers(s.wallpapers, 'all', '', 'added').slice(0, 6);
  const count = s.monitors.length;
  return (
    <Page title="Home">
      <div className="grid grid-cols-[minmax(0,3fr)_minmax(280px,2fr)] gap-6">
        <section aria-label="Current wallpaper">
          {primary
            ? <button type="button" className="block w-full rounded-card" aria-label={`Details of ${titleOf(primary)}`}
                onClick={() => setState({ detailsId: primary.id })}>
                <Thumb wallpaper={primary} className="aspect-[16/8] w-full" />
              </button>
            : <div className="media grid aspect-[16/8] place-items-center text-fg-2">Choose a wallpaper below</div>}
          <div className="mt-4 flex items-center justify-between gap-4">
            <div className="min-w-0">
              <h2 className="section-title truncate">{primary ? titleOf(primary) : 'No wallpaper selected'}</h2>
              <p className="text-fg-2">{status}</p>
            </div>
            <div className="flex shrink-0 gap-2">
              {!s.applied && primary && (
                <button type="button" className="btn btn-accent" onClick={() => void run(api.restore())}>Restore</button>
              )}
              {s.engine.surfaces.length > 0 && (
                <button type="button" className="btn" onClick={() => void run(api.setPaused(!s.engine.userPaused))}>
                  {s.engine.userPaused ? <Play size={15} /> : <Pause size={15} />}
                  {s.engine.userPaused ? 'Resume' : 'Pause'}
                </button>
              )}
              <button type="button" className="btn" onClick={() => void run(api.next())}>
                <SkipForward size={15} />Next
              </button>
            </div>
          </div>
        </section>
        <section aria-label="Displays" className="flex flex-col rounded-card border border-stroke bg-card p-5">
          <button type="button" className="mb-4 flex items-center gap-1 self-start rounded-control"
            onClick={() => navigate('displays')}>
            <h2 className="section-title">Displays</h2><ChevronRight size={18} className="text-fg-2" />
          </button>
          <div className="my-auto">
            <MonitorMap snapshot={s} height={170}
              onSelect={(id) => navigate('displays', { monitorId: id })} />
          </div>
          <p className="mt-4 text-fg-2">
            {count} {count === 1 ? 'display' : 'displays'} connected · {MODES[s.mode]}
          </p>
        </section>
      </div>
      {recent.length > 0 && <Shelf title="Recently used" items={recent} onRemove={onRemove} />}
      <Shelf title="Recently added" items={added} onRemove={onRemove} />
    </Page>
  );
}

function Shelf({ title, items, onRemove }: {
  title: string; items: Wallpaper[]; onRemove: (w: Wallpaper) => void;
}): ReactNode {
  const s = useSnapshot();
  const active = new Set(Object.values(s.assignments).map((a) => a.wallpaperId));
  return (
    <section className="mt-9">
      <h2 className="section-title mb-3">{title}</h2>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-5">
        {items.map((w) => <Card key={w.id} wallpaper={w} active={active.has(w.id)} onRemove={onRemove} />)}
      </div>
    </section>
  );
}
