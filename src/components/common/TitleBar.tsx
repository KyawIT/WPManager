import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Pause, Play, SkipForward, Volume2, VolumeX } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useNowShowing } from '../../hooks/useNowShowing';
import { titleOf } from '../../lib/format';
import { api } from '../../services/api';
import { run, setState, useSnapshot } from '../../stores/app';
import { Thumb } from '../wallpaper/Thumb';

/** Playback controls and window buttons. Empty areas drag the window. */
export function TitleBar() {
  const { settings, engine } = useSnapshot();
  const now = useNowShowing();
  const hasVideo = engine.surfaces.length > 0;
  const setSound = (patch: { muted?: boolean; volume?: number }) =>
    void run(api.saveSettings({ ...settings, ...patch }));
  return (
    <header data-tauri-drag-region className="flex h-14 shrink-0 border-b border-stroke">
      <div data-tauri-drag-region className="flex flex-1 items-center justify-center gap-4 pl-6">
        <div className="flex gap-1">
          <button type="button" className="btn-icon" disabled={!hasVideo}
            title={engine.userPaused ? 'Resume wallpapers' : 'Pause wallpapers'}
            aria-label={engine.userPaused ? 'Resume wallpapers' : 'Pause wallpapers'}
            onClick={() => void run(api.setPaused(!engine.userPaused))}>
            {engine.userPaused ? <Play size={18} fill="currentColor" /> : <Pause size={18} fill="currentColor" />}
          </button>
          <button type="button" className="btn-icon" title="Next wallpaper" aria-label="Next wallpaper"
            onClick={() => void run(api.next())}>
            <SkipForward size={18} fill="currentColor" />
          </button>
        </div>
        <button type="button" disabled={!now.primary}
          onClick={() => now.primary && setState({ detailsId: now.primary.id })}
          className="flex h-10 w-[min(380px,40%)] items-center gap-3 overflow-hidden rounded-control bg-card pr-3 text-left enabled:hover:bg-card-hover">
          {now.primary
            ? <Thumb wallpaper={now.primary} className="h-10 w-[71px] shrink-0 !rounded-none" />
            : <span className="h-10 w-[71px] shrink-0 bg-well" />}
          <span className="min-w-0 flex-1">
            <span className="block truncate text-[13px] font-semibold leading-4">
              {now.primary ? titleOf(now.primary) : 'No wallpaper selected'}
            </span>
            <span className="caption block truncate">{now.status}</span>
          </span>
        </button>
        <VolumeControl muted={settings.muted} volume={settings.volume} disabled={!hasVideo}
          onChange={setSound} />
      </div>
      <WindowButtons />
    </header>
  );
}

function VolumeControl(props: {
  muted: boolean; volume: number; disabled: boolean;
  onChange: (p: { muted?: boolean; volume?: number }) => void;
}) {
  const [value, setValue] = useState(props.volume);
  useEffect(() => setValue(props.volume), [props.volume]);
  const commit = () => {
    if (value !== props.volume) props.onChange({ volume: value, muted: value === 0 });
  };
  const label = props.muted ? 'Unmute' : 'Mute';
  return (
    <div className="flex items-center gap-1">
      <button type="button" className="btn-icon" title={label} aria-label={label}
        disabled={props.disabled} onClick={() => props.onChange({ muted: !props.muted })}>
        {props.muted ? <VolumeX size={18} /> : <Volume2 size={18} />}
      </button>
      <input type="range" min={0} max={100} value={props.muted ? 0 : value} aria-label="Volume"
        className="w-24 disabled:opacity-40" disabled={props.disabled || props.muted}
        onChange={(e) => setValue(Number(e.target.value))} onPointerUp={commit} onKeyUp={commit} />
    </div>
  );
}

function WindowButtons() {
  const [maximized, setMaximized] = useState(false);
  const [hover, setHover] = useState(false);
  const [pressed, setPressed] = useState(false);
  useEffect(() => {
    const w = getCurrentWindow();
    const update = () => void w.isMaximized().then(setMaximized);
    update();
    // The maximise button is covered by a native window for Snap Layouts, so hover arrives here.
    const subscriptions = [
      w.onResized(update),
      listen<boolean>('max-hover', (e) => setHover(e.payload)),
      listen<boolean>('max-pressed', (e) => setPressed(e.payload)),
    ];
    return () => subscriptions.forEach((s) => void s.then((off) => off()));
  }, []);
  const w = getCurrentWindow();
  const base = 'grid h-8 w-[46px] place-items-center transition-colors';
  return (
    <div className="flex">
      <button type="button" tabIndex={-1} aria-label="Minimise" onClick={() => void w.minimize()}
        className={`${base} hover:bg-subtle`}>
        <svg width="10" height="10" stroke="currentColor"><path d="M0 5.5h10" /></svg>
      </button>
      <button type="button" tabIndex={-1} aria-label={maximized ? 'Restore' : 'Maximise'}
        onClick={() => void w.toggleMaximize()}
        className={`${base} ${hover ? 'bg-subtle' : ''} ${pressed ? 'text-fg-3' : ''}`}>
        <svg width="11" height="11" fill="none" stroke="currentColor">
          {maximized
            ? <><rect x=".5" y="2.5" width="7" height="7" rx="1" /><path d="M2.5 2.5v-1a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-1" /></>
            : <rect x=".5" y=".5" width="9" height="9" rx="1" />}
        </svg>
      </button>
      <button type="button" tabIndex={-1} aria-label="Close" onClick={() => void w.close()}
        className={`${base} hover:bg-[#c42b1c] hover:text-white`}>
        <svg width="10" height="10" stroke="currentColor"><path d="m0 0 10 10M10 0 0 10" /></svg>
      </button>
    </div>
  );
}
