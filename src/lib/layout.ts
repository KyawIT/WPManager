import type { FitMode, Rect } from '../types';

export function virtualBounds(rects: Rect[]): Rect {
  if (rects.length === 0) return { x: 0, y: 0, width: 1, height: 1 };
  const x = Math.min(...rects.map((r) => r.x));
  const y = Math.min(...rects.map((r) => r.y));
  return {
    x,
    y,
    width: Math.max(...rects.map((r) => r.x + r.width)) - x,
    height: Math.max(...rects.map((r) => r.y + r.height)) - y,
  };
}

/** Largest scale at which `bounds` fits into the available space. */
export const fitScale = (bounds: Rect, maxWidth: number, maxHeight: number) =>
  Math.min(maxWidth / bounds.width, maxHeight / bounds.height);

/** Position of a wallpaper on a canvas. Mirrors `core::fit::place` in the backend. */
export function place(
  source: { width: number; height: number }, canvas: { width: number; height: number }, fit: FitMode,
): Rect {
  const sx = canvas.width / source.width;
  const sy = canvas.height / source.height;
  const [kx, ky] = {
    fill: [Math.max(sx, sy), Math.max(sx, sy)],
    fit: [Math.min(sx, sy), Math.min(sx, sy)],
    stretch: [sx, sy],
    center: [1, 1],
  }[fit] as [number, number];
  const width = source.width * kx;
  const height = source.height * ky;
  return { x: (canvas.width - width) / 2, y: (canvas.height - height) / 2, width, height };
}
