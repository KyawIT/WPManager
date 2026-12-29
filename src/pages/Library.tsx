import { Grid2x2, ImagePlus, List, SearchX } from 'lucide-react';
import { useMemo } from 'react';
import { Empty, Page, Segmented, Select } from '../components/common/controls';
import { Card, Row } from '../components/wallpaper/Card';
import { pickAndImport } from '../hooks/useImport';
import { type Filter, selectWallpapers, type Sort } from '../lib/library';
import { setState, useApp, useSnapshot } from '../stores/app';
import type { Wallpaper } from '../types';

const SORTS: { value: Sort; label: string }[] = [
  { value: 'added', label: 'Recently added' }, { value: 'used', label: 'Recently used' },
  { value: 'name', label: 'Name' }, { value: 'size', label: 'File size' },
  { value: 'resolution', label: 'Resolution' },
];

export function Library({ onRemove }: { onRemove: (w: Wallpaper) => void }) {
  const s = useSnapshot();
  const filter = useApp((a) => a.filter);
  const query = useApp((a) => a.query);
  const sort = useApp((a) => a.sort);
  const view = useApp((a) => a.view);
  const items = useMemo(
    () => selectWallpapers(s.wallpapers, filter, query, sort), [s.wallpapers, filter, query, sort]);
  const active = new Set(Object.values(s.assignments).map((a) => a.wallpaperId));
  const missing = s.wallpapers.filter((w) => w.missing).length;
  const filters: { value: Filter; label: string }[] = [
    { value: 'all', label: 'All' }, { value: 'image', label: 'Images' }, { value: 'video', label: 'Videos' },
    { value: 'favorites', label: 'Favourites' },
    ...(missing || filter === 'missing' ? [{ value: 'missing' as const, label: `Missing (${missing})` }] : []),
  ];
  const importButton = (
    <button type="button" className="btn btn-accent" onClick={() => void pickAndImport()}>
      <ImagePlus size={16} />Import media
    </button>
  );
  return (
    <Page title="My Wallpapers" actions={s.wallpapers.length > 0 && importButton}>
      {s.wallpapers.length === 0
        ? <Empty icon={<ImagePlus size={44} strokeWidth={1.3} />} title="Your library is empty"
            text="Import images and videos, or drop them anywhere in this window. Your files stay where they are."
            action={importButton} />
        : <>
            <div className="mb-5 flex flex-wrap items-center gap-3">
              <Segmented label="Filter" value={filter} options={filters} onChange={(f) => setState({ filter: f })} />
              <span className="caption flex-1">{items.length} {items.length === 1 ? 'item' : 'items'}</span>
              <Select label="Sort by" value={sort} options={SORTS} onChange={(v) => setState({ sort: v })} className="w-44" />
              <Segmented label="Layout" value={view} onChange={(v) => setState({ view: v })} options={[
                { value: 'grid', label: 'Grid', icon: <Grid2x2 size={16} /> },
                { value: 'list', label: 'List', icon: <List size={16} /> },
              ]} />
            </div>
            {items.length === 0
              ? <Empty icon={<SearchX size={40} strokeWidth={1.3} />} title="Nothing here"
                  text={query ? `No wallpaper matches “${query}”.` : 'No wallpaper matches this filter.'}
                  action={<button type="button" className="btn"
                    onClick={() => setState({ query: '', filter: 'all' })}>Show all</button>} />
              : view === 'grid'
                ? <div className="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-x-5 gap-y-6">
                    {items.map((w) => <Card key={w.id} wallpaper={w} active={active.has(w.id)} onRemove={onRemove} />)}
                  </div>
                : <div>{items.map((w) => <Row key={w.id} wallpaper={w} active={active.has(w.id)} onRemove={onRemove} />)}</div>}
          </>}
    </Page>
  );
}
