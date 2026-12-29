import {
  BatteryMedium, Brush, Cpu, Database, HardDrive, type LucideIcon, Maximize, Minimize2, MoonStar, Palette,
  PanelBottomClose, Power, Repeat, RotateCcw, Volume2,
} from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import { Page, Select, Toggle } from '../components/common/controls';
import { formatBytes } from '../lib/format';
import { api } from '../services/api';
import { notify, run, useApp, useSnapshot } from '../stores/app';
import type { Settings as Values, Theme } from '../types';

const ACCENTS = ['#60cdff', '#4cc2a0', '#7fba57', '#e8b339', '#f7894a', '#f1707b', '#e07ac0', '#a18cf0'];
type Flag = { [K in keyof Values]: Values[K] extends boolean ? K : never }[keyof Values];

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-7">
      <h2 className="mb-2 font-semibold">{title}</h2>
      <div className="space-y-[3px]">{children}</div>
    </section>
  );
}

function Item(props: { icon: LucideIcon; title: string; text?: ReactNode; children: ReactNode }) {
  const Icon = props.icon;
  return (
    <div className="flex min-h-[68px] items-center gap-5 rounded-control border border-stroke bg-card px-5 py-3">
      <Icon size={20} strokeWidth={1.6} className="shrink-0" />
      <div className="min-w-0 flex-1">
        <p>{props.title}</p>
        {props.text && <div className="caption break-words">{props.text}</div>}
      </div>
      {props.children}
    </div>
  );
}

export function Settings() {
  const { settings: s } = useSnapshot();
  const env = useApp((a) => a.environment);
  const save = (patch: Partial<Values>) => void run(api.saveSettings({ ...s, ...patch }));
  const flag = (key: Flag, icon: LucideIcon, title: string, text?: string) => (
    <Item icon={icon} title={title} text={text}>
      <Toggle label={title} checked={s[key]} onChange={(on) => save({ [key]: on })} />
    </Item>
  );
  const [cache, setCache] = useState<number | null>(null);
  const [cleaning, setCleaning] = useState(false);
  useEffect(() => void run(api.cacheSize()).then((v) => setCache(v ?? null)), []);
  const clean = async () => {
    setCleaning(true);
    const freed = await run(api.cleanCache());
    if (freed !== undefined) notify(freed ? `${formatBytes(freed)} freed.` : 'There was nothing to clean up.');
    setCache((await run(api.cacheSize())) ?? null);
    setCleaning(false);
  };
  return (
    <Page title="Settings">
      <div className="max-w-[1000px]">
        <Group title="General">
          {flag('startWithWindows', Power, 'Start with Windows')}
          {flag('closeToTray', PanelBottomClose, 'Minimise to system tray',
            'Closing the window keeps your wallpapers running. When off, closing exits WPManager.')}
          {flag('launchMinimized', Minimize2, 'Launch minimised', 'Start in the system tray without opening the window')}
          {flag('restoreOnLaunch', RotateCcw, 'Restore previous wallpaper', 'Apply your last configuration when WPManager starts')}
        </Group>
        <Group title="Performance">
          {flag('pauseOnFullscreen', Maximize, 'Pause behind fullscreen apps', 'Applies to each display separately')}
          {flag('pauseOnBattery', BatteryMedium, 'Pause on battery power')}
          {flag('hardwareAcceleration', Cpu, 'Hardware video decoding', 'Turn off only if videos show glitches. Uses more CPU.')}
        </Group>
        <Group title="Appearance">
          <Item icon={Brush} title="Theme">
            <Select<Theme> label="Theme" value={s.theme} className="w-44" onChange={(theme) => save({ theme })} options={[
              { value: 'dark', label: 'Dark' }, { value: 'light', label: 'Light' }, { value: 'system', label: 'Follow Windows' },
            ]} />
          </Item>
          <Item icon={Palette} title="Accent colour">
            <div role="radiogroup" aria-label="Accent colour" className="flex items-center gap-2">
              <button type="button" role="radio" aria-checked={s.accent === 'system'} onClick={() => save({ accent: 'system' })}
                className={`btn ${s.accent === 'system' ? '!border-fg' : ''}`}>Windows</button>
              {ACCENTS.map((c) => (
                <button key={c} type="button" role="radio" aria-checked={s.accent === c} aria-label={c}
                  onClick={() => save({ accent: c })} style={{ background: c }}
                  className={`size-7 rounded-full ${s.accent === c ? 'outline-2 outline-offset-2 outline-fg' : ''}`} />
              ))}
            </div>
          </Item>
        </Group>
        <Group title="Playback">
          {flag('loopVideo', Repeat, 'Loop videos', 'When off, a video stops on its last frame')}
          <Volume value={s.volume} muted={s.muted} onChange={(p) => save(p)} />
          {flag('resumeAfterSleep', MoonStar, 'Resume after sleep', 'When off, videos stay paused after waking up')}
        </Group>
        <Group title="Storage">
          <Item icon={HardDrive} title="Thumbnail cache"
            text={<>{env?.thumbnails}{cache !== null && ` · ${formatBytes(cache)}`}</>}>
            <button type="button" className="btn" disabled={cleaning} onClick={() => void clean()}>
              {cleaning ? 'Cleaning…' : 'Clean up'}</button>
          </Item>
          <Item icon={Database} title="Database" text={env?.database}>
            <button type="button" className="btn" onClick={() => void run(api.revealDatabase())}>Show in Explorer</button>
          </Item>
        </Group>
      </div>
    </Page>
  );
}

function Volume(props: {
  value: number; muted: boolean; onChange: (p: { volume?: number; muted?: boolean }) => void;
}) {
  const [v, setV] = useState(props.value);
  useEffect(() => setV(props.value), [props.value]);
  const commit = () => v !== props.value && props.onChange({ volume: v });
  return (
    <Item icon={Volume2} title="Sound" text="Volume of video wallpapers">
      <input type="range" min={0} max={100} value={v} disabled={props.muted} aria-label="Default volume"
        className="w-40 disabled:opacity-40" onChange={(e) => setV(Number(e.target.value))}
        onPointerUp={commit} onKeyUp={commit} />
      <span className="w-8 text-right">{v}</span>
      <Toggle label="Sound" checked={!props.muted} onChange={(on) => props.onChange({ muted: !on })} />
    </Item>
  );
}
