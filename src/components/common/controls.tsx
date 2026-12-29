import { ChevronDown } from 'lucide-react';
import { type ReactNode, useEffect, useRef } from 'react';

export function Toggle(props: {
  checked: boolean; onChange: (on: boolean) => void; label: string; disabled?: boolean;
}) {
  const { checked } = props;
  return (
    <button
      type="button" role="switch" aria-checked={checked} aria-label={props.label}
      disabled={props.disabled} onClick={() => props.onChange(!checked)}
      className="group flex items-center gap-3 rounded-control disabled:opacity-40"
    >
      <span className="w-6 text-right">{checked ? 'On' : 'Off'}</span>
      <span
        className={`flex h-5 w-10 items-center rounded-full border px-[3px] transition-colors ${
          checked ? 'border-transparent bg-accent' : 'border-fg-3 bg-well'}`}
      >
        <span
          className={`size-3 rounded-full transition-transform group-hover:scale-110 ${
            checked ? 'translate-x-5 bg-on-accent' : 'bg-fg-2'}`}
        />
      </span>
    </button>
  );
}

export function Select<T extends string | number>(props: {
  value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; label: string;
  disabled?: boolean; className?: string;
}) {
  return (
    <span className={`relative inline-flex ${props.className ?? ''}`}>
      <select
        className="field w-full appearance-none pr-8" value={props.value} aria-label={props.label}
        disabled={props.disabled}
        onChange={(e) => {
          const chosen = props.options.find((o) => String(o.value) === e.target.value);
          if (chosen) props.onChange(chosen.value);
        }}
      >
        {props.options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
      </select>
      <ChevronDown size={14} className="pointer-events-none absolute right-2.5 top-[9px] text-fg-2" />
    </span>
  );
}

export function Segmented<T extends string>(props: {
  value: T; options: { value: T; label: string; icon?: ReactNode }[]; onChange: (v: T) => void;
  label: string;
}) {
  return (
    <div role="radiogroup" aria-label={props.label}
      className="inline-flex rounded-control border border-stroke bg-well p-0.5">
      {props.options.map((o) => (
        <button
          key={o.value} type="button" role="radio" aria-checked={o.value === props.value}
          title={o.icon ? o.label : undefined} aria-label={o.label}
          onClick={() => props.onChange(o.value)}
          className={`flex h-[26px] items-center rounded-[3px] px-3 ${
            o.value === props.value ? 'bg-control-hover font-semibold' : 'text-fg-2 hover:bg-subtle'}`}
        >
          {o.icon ?? o.label}
        </button>
      ))}
    </div>
  );
}

/** Uses the native dialog element for focus trapping and Escape. */
export function Dialog(props: {
  title: string; children: ReactNode; onClose: () => void; actions: ReactNode; wide?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => { ref.current?.showModal(); }, []);
  return (
    <dialog ref={ref} aria-label={props.title} className={props.wide ? "w-[720px]" : "w-[420px]"}
      onCancel={(e) => { e.preventDefault(); props.onClose(); }}
      onMouseDown={(e) => { if (e.target === ref.current) props.onClose(); }}>
      <div className="p-6">
        <h2 className="mb-3 font-display text-xl font-semibold">{props.title}</h2>
        {props.children}
      </div>
      <div className="flex justify-end gap-2 border-t border-stroke bg-well p-6 [&>*]:min-w-28">
        {props.actions}
      </div>
    </dialog>
  );
}

export function Confirm(props: {
  title: string; text: string; action: string; onConfirm: () => void; onClose: () => void;
}) {
  return (
    <Dialog title={props.title} onClose={props.onClose} actions={
      <>
        <button type="button" className="btn btn-accent"
          onClick={() => { props.onClose(); props.onConfirm(); }}>{props.action}</button>
        <button type="button" className="btn" autoFocus onClick={props.onClose}>Cancel</button>
      </>
    }>
      <p className="text-fg-2">{props.text}</p>
    </Dialog>
  );
}

export function Empty(props: { icon: ReactNode; title: string; text: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center gap-2 py-20 text-center">
      <div className="mb-2 text-fg-3">{props.icon}</div>
      <h2 className="section-title">{props.title}</h2>
      <p className="max-w-sm text-fg-2">{props.text}</p>
      {props.action && <div className="mt-4">{props.action}</div>}
    </div>
  );
}

export function Page(props: { title: string; actions?: ReactNode; children: ReactNode }) {
  return (
    <div className="fade mx-auto max-w-[1400px] px-9 pb-12 pt-6">
      <header className="mb-5 flex min-h-9 flex-wrap items-center justify-between gap-3">
        <h1 className="page-title">{props.title}</h1>
        {props.actions && <div className="flex items-center gap-2">{props.actions}</div>}
      </header>
      {props.children}
    </div>
  );
}
