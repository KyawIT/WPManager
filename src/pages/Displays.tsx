import { Copy, LayoutGrid, type LucideIcon, RectangleHorizontal } from 'lucide-react';
import { useState } from 'react';
import { Page, Select } from '../components/common/controls';
import { MonitorMap } from '../components/displays/MonitorMap';
import { Picker } from '../components/displays/Picker';
import { Thumb } from '../components/wallpaper/Thumb';
import { describeSurface, wallpaperOn } from '../hooks/useNowShowing';
import { displayNumber, formatResolution, titleOf } from '../lib/format';
import { virtualBounds } from '../lib/layout';
import { api } from '../services/api';
import { run, setState, useApp, useSnapshot } from '../stores/app';
import { ALL_MONITORS, type FitMode, type Monitor, type WallpaperMode } from '../types';

const MODES: { value: WallpaperMode; title: string; text: string; icon: LucideIcon }[] = [
  { value: 'sync', title: 'Sync', text: 'The same wallpaper on every display', icon: Copy },
  { value: 'independent', title: 'Independent', text: 'A different wallpaper on each display', icon: LayoutGrid },
  { value: 'span', title: 'Span', text: 'One wallpaper across all displays', icon: RectangleHorizontal },
];
const FITS: { value: FitMode; label: string }[] = [
  { value: 'fill', label: 'Fill' }, { value: 'fit', label: 'Fit' },
  { value: 'stretch', label: 'Stretch' }, { value: 'center', label: 'Centre' },
];

export function Displays() {
  const s = useSnapshot();
  const chosen = useApp((a) => a.monitorId);
  const selected = s.monitors.find((m) => m.id === chosen) ?? s.monitors.find((m) => m.primary) ?? s.monitors[0];
  if (!selected) return <Page title="Displays"><p>No display is connected.</p></Page>;
  const bounds = virtualBounds(s.monitors.map((m) => m.rect));
  return (
    <Page title="Displays">
      {s.engine.error && (
        <p role="alert" className="mb-4 rounded-card border border-stroke bg-card p-4">
          Videos cannot be shown behind the desktop icons right now, so a still image is used.
          <span className="caption mt-1 block">{s.engine.error}</span>
        </p>
      )}
      <div className="rounded-card border border-stroke bg-card px-6 py-7">
        <MonitorMap snapshot={s} height={260} selectedId={s.mode === 'span' ? null : selected.id}
          onSelect={(id) => setState({ monitorId: id })} />
      </div>
      <div role="radiogroup" aria-label="Wallpaper mode" className="mt-4 grid grid-cols-3 gap-3">
        {MODES.map(({ value, title, text, icon: Icon }) => {
          const on = s.mode === value;
          return (
            <button key={value} type="button" role="radio" aria-checked={on}
              onClick={() => !on && void run(api.setMode(value))}
              className={`flex items-center gap-4 rounded-card border p-4 text-left transition-colors ${
                on ? 'border-accent bg-card-hover outline-1 outline-accent' : 'border-stroke bg-card hover:bg-card-hover'}`}>
              <Icon size={22} strokeWidth={1.6} className={`shrink-0 ${on ? 'text-accent' : 'text-fg-2'}`} />
              <span><span className="block font-semibold">{title}</span><span className="caption block">{text}</span></span>
            </button>
          );
        })}
      </div>
      <div className="mt-4 space-y-3">
        {s.mode === 'independent'
          ? <Assignment key={selected.id} target={selected} title={`Display ${displayNumber(selected)}: ${selected.name}`} />
          : <Assignment key={s.mode} target={null}
              title={s.mode === 'span' ? `Combined desktop, ${bounds.width} × ${bounds.height}` : 'All displays'} />}
        {s.mode !== 'span' && <Facts monitor={selected} />}
        {s.mode === 'independent' && s.disconnected.length > 0 && (
          <p className="caption px-1">
            Remembered for when they are connected again: {s.disconnected.map((d) => d.name).join(', ')}
          </p>
        )}
      </div>
    </Page>
  );
}

function Assignment({ target, title }: { target: Monitor | null; title: string }) {
  const s = useSnapshot();
  const [picking, setPicking] = useState(false);
  const primary = s.monitors.find((m) => m.primary) ?? s.monitors[0];
  const monitor = target ?? primary;
  if (!monitor) return null;
  const w = wallpaperOn(s, monitor.id);
  const key = target ? target.id : ALL_MONITORS;
  const fit = s.assignments[key]?.fit ?? 'fill';
  const status = describeSurface(s, s.mode === 'span' ? ALL_MONITORS : monitor.id, w);
  return (
    <section className="flex items-center gap-5 rounded-card border border-stroke bg-card p-4">
      {w ? <Thumb wallpaper={w} className="h-[81px] w-36 shrink-0" />
        : <span className="media h-[81px] w-36 shrink-0" />}
      <div className="min-w-0 flex-1">
        <h2 className="caption">{title}</h2>
        <p className="truncate font-semibold">{w ? titleOf(w) : 'No wallpaper assigned'}</p>
        <p className="caption">{w ? `${status} · ${formatResolution(w)}` : 'Choose one from your library'}</p>
      </div>
      <Select label="Fit" value={fit} options={FITS} disabled={!w} className="w-28"
        onChange={(f) => void run(api.setFit(target?.id ?? null, f))} />
      <button type="button" className="btn btn-accent" onClick={() => setPicking(true)}>Choose wallpaper</button>
      {picking && (
        <Picker title={title} selected={w ? [w.id] : []} onClose={() => setPicking(false)}
          onPick={(p) => { setPicking(false); void run(api.apply(p.id, target?.id ?? null)); }} />
      )}
    </section>
  );
}

function Facts({ monitor: m }: { monitor: Monitor }) {
  const portrait = m.orientation.startsWith('portrait');
  const facts = [
    ['Display', `${displayNumber(m)}: ${m.name}`],
    ['Resolution', `${m.rect.width} × ${m.rect.height}`],
    ['Refresh rate', m.refreshHz > 1 ? `${m.refreshHz} Hz` : 'Default'],
    ['Scale', `${Math.round((m.dpi / 96) * 100)} %`],
    ['Orientation', `${portrait ? 'Portrait' : 'Landscape'}${m.orientation.endsWith('Flipped') ? ' (flipped)' : ''}`],
    ['Position', `${m.rect.x}, ${m.rect.y}`],
    ['Primary', m.primary ? 'Yes' : 'No'],
  ];
  return (
    <dl className="grid grid-cols-[repeat(auto-fit,minmax(110px,1fr))] gap-4 rounded-card border border-stroke bg-card p-4">
      {facts.map(([k, v]) => <div key={k}><dt className="caption">{k}</dt><dd>{v}</dd></div>)}
    </dl>
  );
}
