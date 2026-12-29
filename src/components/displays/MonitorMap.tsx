import { useEffect, useRef, useState } from 'react';
import { wallpaperOn } from '../../hooks/useNowShowing';
import { displayNumber } from '../../lib/format';
import { fitScale, place, virtualBounds } from '../../lib/layout';
import { fileUrl } from '../../services/api';
import { ALL_MONITORS, type Assignment, type Monitor, type Rect, type Snapshot, type Wallpaper } from '../../types';

/**
 * Scaled picture of the real virtual desktop. Wallpapers are placed with the same maths as the
 * engine, so cropping and span continuity match what the displays show.
 */
export function MonitorMap(props: {
  snapshot: Snapshot; height: number; selectedId?: string | null; onSelect?: (id: string) => void;
}) {
  const { snapshot: s } = props;
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useEffect(() => {
    const o = new ResizeObserver(([e]) => e && setWidth(e.contentRect.width));
    if (box.current) o.observe(box.current);
    return () => o.disconnect();
  }, []);
  const bounds = virtualBounds(s.monitors.map((m) => m.rect));
  const scale = width ? fitScale(bounds, width, props.height) : 0;
  return (
    <div ref={box} className="flex items-center justify-center" style={{ height: props.height }}>
      <div className="relative" style={{ width: bounds.width * scale, height: bounds.height * scale }}>
        {scale > 0 && s.monitors.map((m) => (
          <MonitorTile key={m.id} snapshot={s} monitor={m} bounds={bounds} scale={scale}
            selected={props.selectedId === m.id} onSelect={props.onSelect} />
        ))}
      </div>
    </div>
  );
}

function MonitorTile({ snapshot: s, monitor: m, bounds, scale, selected, onSelect }: {
  snapshot: Snapshot; monitor: Monitor; bounds: Rect; scale: number; selected: boolean;
  onSelect?: (id: string) => void;
}) {
  const wallpaper = wallpaperOn(s, m.id);
  const assignment = s.assignments[s.mode === 'independent' ? m.id : ALL_MONITORS];
  // 3 px gap between tiles, taken from inside so positions stay exact.
  const style = {
    left: (m.rect.x - bounds.x) * scale + 1.5, top: (m.rect.y - bounds.y) * scale + 1.5,
    width: m.rect.width * scale - 3, height: m.rect.height * scale - 3,
  };
  const label = `Display ${displayNumber(m)}, ${m.name}, ${m.rect.width} by ${m.rect.height}${m.primary ? ', primary' : ''}`;
  const content = (
    <>
      {wallpaper && assignment && (
        <Picture wallpaper={wallpaper} assignment={assignment} scale={scale}
          canvas={s.mode === 'span' ? bounds : m.rect} viewport={m.rect} />
      )}
      <span className="absolute bottom-2 left-2 rounded-control bg-black/65 px-2 py-0.5 text-xs font-semibold text-white">
        {displayNumber(m)}{m.primary && scale * m.rect.width > 120 ? ' · Primary' : ''}
      </span>
    </>
  );
  const look = `absolute overflow-hidden rounded-[6px] bg-black ${
    selected ? 'outline-2 outline-offset-1 outline-accent' : 'outline-1 outline-stroke-strong'}`;
  return onSelect
    ? <button type="button" aria-label={label} aria-pressed={selected} title={m.name} style={style}
        className={look} onClick={() => onSelect(m.id)}>{content}</button>
    : <div role="img" aria-label={label} style={style} className={look}>{content}</div>;
}

function Picture({ wallpaper: w, assignment, canvas, viewport, scale }: {
  wallpaper: Wallpaper; assignment: Assignment; canvas: Rect; viewport: Rect; scale: number;
}) {
  if (!w.thumbnail) return null;
  const source = { width: w.width || 16, height: w.height || 9 };
  const p = place(source, canvas, assignment.fit);
  return (
    <img src={fileUrl(w.thumbnail)} alt="" className="absolute max-w-none" style={{
      left: (p.x + canvas.x - viewport.x) * scale - 1.5, top: (p.y + canvas.y - viewport.y) * scale - 1.5,
      width: p.width * scale, height: p.height * scale,
    }} />
  );
}
