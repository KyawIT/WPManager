import { CircleAlert, Info, X } from 'lucide-react';
import { dismiss, useApp } from '../../stores/app';

export function Notices() {
  const notices = useApp((s) => s.notices);
  const importing = useApp((s) => s.importing);
  return (
    <div aria-live="polite"
      className="pointer-events-none fixed bottom-5 right-6 z-50 flex w-[360px] flex-col gap-2 [&>*]:pointer-events-auto">
      {importing && (
        <div className="fade rounded-card border border-stroke-strong bg-flyout p-4 shadow-flyout">
          <p>Importing {importing.done + 1} of {importing.total}…</p>
          <div className="mt-3 h-[3px] rounded-full bg-control">
            <div className="h-full rounded-full bg-accent transition-[width]"
              style={{ width: `${(importing.done / importing.total) * 100}%` }} />
          </div>
        </div>
      )}
      {notices.map((n) => (
        <div key={n.id} role={n.tone === 'error' ? 'alert' : 'status'}
          className="fade flex items-start gap-3 rounded-card border border-stroke-strong bg-flyout py-3 pl-4 pr-2 shadow-flyout">
          {n.tone === 'error'
            ? <CircleAlert size={18} className="mt-0.5 shrink-0 text-danger" />
            : <Info size={18} className="mt-0.5 shrink-0 text-accent" />}
          <p className="min-w-0 flex-1 whitespace-pre-line break-words">{n.text}</p>
          <button type="button" className="btn-icon !size-6" aria-label="Dismiss" onClick={() => dismiss(n.id)}>
            <X size={14} />
          </button>
        </div>
      ))}
    </div>
  );
}
