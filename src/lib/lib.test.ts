import { describe, expect, it } from 'vitest';
import type { Wallpaper } from '../types';
import { textOn } from './color';
import { formatBytes, formatDuration, formatInterval } from './format';
import { place, virtualBounds } from './layout';
import { selectWallpapers } from './library';

const w = (id: number, o: Partial<Wallpaper>): Wallpaper => ({
  id, path: '', kind: 'image', fileName: `${id}.jpg`, width: 10, height: 10, duration: null,
  fileSize: 1, thumbnail: null, favorite: false, importedAt: id, lastUsedAt: null, missing: false, ...o,
});

describe('format', () => {
  it('formats sizes, durations and intervals', () => {
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(formatBytes(3 * 1024 ** 3)).toBe('3.0 GB');
    expect(formatDuration(4.2)).toBe('0:04');
    expect(formatDuration(3725)).toBe('1:02:05');
    expect([0, 1, 30, 60, 180, 1440].map(formatInterval)).toEqual([
      'Only manually', 'Every minute', 'Every 30 minutes', 'Every hour', 'Every 3 hours', 'Every day',
    ]);
  });
});

describe('layout', () => {
  it('handles negative and offset monitors', () => {
    expect(virtualBounds([
      { x: 0, y: 0, width: 2560, height: 1440 }, { x: -1080, y: -240, width: 1080, height: 1920 },
    ])).toEqual({ x: -1080, y: -240, width: 3640, height: 1920 });
  });
  it('matches the backend placement', () => {
    const p = place({ width: 1920, height: 1080 }, { width: 3440, height: 1440 }, 'fill');
    expect(p).toEqual({ x: 0, y: -247.5, width: 3440, height: 1935 });
    expect(place({ width: 100, height: 50 }, { width: 200, height: 200 }, 'center'))
      .toEqual({ x: 50, y: 75, width: 100, height: 50 });
  });
});

describe('library', () => {
  const all = [
    w(1, { fileName: 'Lake 10.jpg', favorite: true }), w(2, { fileName: 'lake 9.mp4', kind: 'video' }),
    w(3, { fileName: 'City.png', missing: true }),
  ];
  const ids = (...a: Parameters<typeof selectWallpapers> extends [unknown, ...infer R] ? R : never) =>
    selectWallpapers(all, ...a).map((x) => x.id);
  it('filters, searches and sorts', () => {
    expect(ids('all', '', 'added')).toEqual([3, 2, 1]);
    expect(ids('all', 'LAKE', 'name')).toEqual([2, 1]);
    expect(ids('video', '', 'added')).toEqual([2]);
    expect(ids('favorites', '', 'added')).toEqual([1]);
    expect(ids('missing', '', 'added')).toEqual([3]);
  });
});

describe('color', () => {
  it('chooses readable text', () => {
    expect(textOn('#60cdff')).toBe('#000000');
    expect(textOn('#003e92')).toBe('#ffffff');
  });
});
