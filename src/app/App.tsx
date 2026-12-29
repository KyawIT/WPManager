import { ImagePlus } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { ErrorBoundary } from '../components/common/ErrorBoundary';
import { Notices } from '../components/common/Notices';
import { TitleBar } from '../components/common/TitleBar';
import { Sidebar } from '../components/sidebar/Sidebar';
import { Details } from '../components/wallpaper/Details';
import { useRemoval } from '../components/wallpaper/useRemoval';
import { useFileDrop } from '../hooks/useImport';
import { useTheme } from '../hooks/useTheme';
import { Displays } from '../pages/Displays';
import { Home } from '../pages/Home';
import { Library } from '../pages/Library';
import { Playlists } from '../pages/Playlists';
import { Settings } from '../pages/Settings';
import { useApp } from '../stores/app';

export function App() {
  useTheme();
  const ready = useApp((s) => s.snapshot !== null && s.environment !== null);
  const failure = useApp((s) => s.startupError);
  if (failure) {
    return (
      <main role="alert" className="grid h-full place-items-center bg-page p-10 text-center">
        <div><h1 className="section-title">WPManager could not load</h1><p className="mt-2 text-fg-2">{failure}</p></div>
      </main>
    );
  }
  if (!ready) return <main aria-busy="true" data-tauri-drag-region className="h-full bg-page" />;
  return <Shell />;
}

function Shell() {
  const page = useApp((s) => s.page);
  const detailsId = useApp((s) => s.detailsId);
  const snapshot = useApp((s) => s.snapshot);
  const dragging = useFileDrop();
  const removal = useRemoval();
  const scroller = useRef<HTMLElement>(null);
  const details = snapshot?.wallpapers.find((w) => w.id === detailsId);
  useEffect(() => {
    // Braces matter: scrollTo returns a promise in current Chromium, not undefined.
    void scroller.current?.scrollTo(0, 0);
  }, [page, detailsId]);
  const active = Object.values(snapshot?.assignments ?? {}).some((a) => a.wallpaperId === detailsId);
  return (
    <div className="flex h-full">
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col border-l border-stroke bg-page">
        <TitleBar />
        {snapshot?.error && (
          <p role="alert" className="border-b border-stroke bg-card px-9 py-3">
            <span className="text-danger">The wallpaper could not be applied.</span> {snapshot.error}
          </p>
        )}
        <main ref={scroller} className="min-h-0 flex-1 overflow-y-auto">
          <ErrorBoundary key={`${page}${detailsId}`}>
          {details ? <Details wallpaper={details} active={active} onRemove={removal.ask} />
            : page === 'home' ? <Home onRemove={removal.ask} />
            : page === 'library' ? <Library onRemove={removal.ask} />
            : page === 'playlists' ? <Playlists />
            : page === 'displays' ? <Displays />
            : <Settings />}
          </ErrorBoundary>
        </main>
      </div>
      {dragging && (
        <div className="fade pointer-events-none fixed inset-3 z-40 grid place-items-center rounded-card border-2 border-dashed border-accent bg-flyout/90">
          <p className="section-title flex items-center gap-3"><ImagePlus size={26} />Drop to import</p>
        </div>
      )}
      <Notices />
      {removal.dialog}
    </div>
  );
}
