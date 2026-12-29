import { FileQuestion, ImageOff } from 'lucide-react';
import { useState } from 'react';
import { fileUrl } from '../../services/api';
import type { Wallpaper } from '../../types';

export function Thumb({ wallpaper: w, className = '' }: { wallpaper: Wallpaper; className?: string }) {
  const [broken, setBroken] = useState<string | null>(null);
  const usable = w.thumbnail && broken !== w.thumbnail;
  return (
    <span className={`media block ${className}`}>
      {usable
        ? <img src={fileUrl(w.thumbnail!)} alt="" loading="lazy" decoding="async"
            onError={() => setBroken(w.thumbnail)}
            className={`size-full object-cover ${w.missing ? 'opacity-35 grayscale' : ''}`} />
        : <span className="grid size-full place-items-center text-fg-3">
            {w.missing ? <FileQuestion size={24} /> : <ImageOff size={24} />}
          </span>}
    </span>
  );
}
