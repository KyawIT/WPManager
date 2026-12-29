import type { Wallpaper } from '../types';

export type Filter = 'all' | 'image' | 'video' | 'favorites' | 'missing';
export type Sort = 'added' | 'name' | 'size' | 'resolution' | 'used';

const pixels = (w: Wallpaper) => (w.width ?? 0) * (w.height ?? 0);
const byName = (a: Wallpaper, b: Wallpaper) =>
  a.fileName.localeCompare(b.fileName, undefined, { numeric: true, sensitivity: 'base' });

const comparators: Record<Sort, (a: Wallpaper, b: Wallpaper) => number> = {
  added: (a, b) => b.importedAt - a.importedAt || b.id - a.id,
  name: byName,
  size: (a, b) => b.fileSize - a.fileSize || byName(a, b),
  resolution: (a, b) => pixels(b) - pixels(a) || byName(a, b),
  used: (a, b) => (b.lastUsedAt ?? 0) - (a.lastUsedAt ?? 0) || byName(a, b),
};

export function selectWallpapers(
  all: Wallpaper[], filter: Filter, query: string, sort: Sort,
): Wallpaper[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return all
    .filter((w) => {
      if (filter === 'favorites' && !w.favorite) return false;
      if (filter === 'missing' && !w.missing) return false;
      if ((filter === 'image' || filter === 'video') && w.kind !== filter) return false;
      const name = w.fileName.toLowerCase();
      return words.every((q) => name.includes(q));
    })
    .sort(comparators[sort]);
}
