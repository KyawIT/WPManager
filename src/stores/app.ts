import { listen } from '@tauri-apps/api/event';
import { useSyncExternalStore } from 'react';
import type { Filter, Sort } from '../lib/library';
import { api } from '../services/api';
import type { Environment, Snapshot, UpdateStatus } from '../types';

export type Page = 'home' | 'library' | 'playlists' | 'displays' | 'settings';
const PAGES: Page[] = ['home', 'library', 'playlists', 'displays', 'settings'];

export interface Notice {
  id: number;
  tone: 'error' | 'info';
  text: string;
}

/** View state. Everything about wallpapers comes from the backend snapshot. */
export interface AppState {
  snapshot: Snapshot | null;
  environment: Environment | null;
  startupError: string | null;
  page: Page;
  query: string;
  filter: Filter;
  sort: Sort;
  view: 'grid' | 'list';
  detailsId: number | null;
  playlistId: number | null;
  monitorId: string | null;
  importing: { done: number; total: number } | null;
  notices: Notice[];
  update: UpdateStatus;
}

const initialPage = () => {
  const hash = window.location.hash.slice(1) as Page;
  return PAGES.includes(hash) ? hash : 'home';
};

let state: AppState = {
  snapshot: null, environment: null, startupError: null, page: initialPage(), query: '',
  filter: 'all', sort: 'added', view: 'grid', detailsId: null, playlistId: null, monitorId: null,
  importing: null, notices: [], update: { state: 'idle' },
};
const listeners = new Set<() => void>();

export function setState(patch: Partial<AppState>) {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
}
export const getState = () => state;

export function useApp<T>(select: (s: AppState) => T): T {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => select(state),
  );
}

/** Only rendered once the first snapshot has arrived. */
export function useSnapshot(): Snapshot {
  const s = useApp((a) => a.snapshot);
  if (!s) throw new Error('snapshot is not loaded');
  return s;
}

export const navigate = (page: Page, patch: Partial<AppState> = {}) =>
  setState({ page, detailsId: null, ...patch });

let nextNotice = 1;
export function notify(text: string, tone: Notice['tone'] = 'info') {
  const id = nextNotice++;
  setState({ notices: [...state.notices.slice(-2), { id, tone, text }] });
  window.setTimeout(() => dismiss(id), tone === 'error' ? 9000 : 4500);
}
export const dismiss = (id: number) =>
  setState({ notices: state.notices.filter((n) => n.id !== id) });

/** Runs a backend call and shows a failure to the user. Returns undefined when it failed. */
export async function run<T>(action: Promise<T>): Promise<T | undefined> {
  try {
    return await action;
  } catch (e) {
    notify(typeof e === 'string' ? e : String((e as Error).message ?? e), 'error');
    return undefined;
  }
}

let loading = false;
let stale = false;
/** Reloads the snapshot; bursts of change events lead to at most one extra request. */
async function refresh() {
  if (loading) {
    stale = true;
    return;
  }
  loading = true;
  do {
    stale = false;
    const snapshot = await run(api.snapshot());
    if (snapshot) setState({ snapshot });
  } while (stale);
  loading = false;
}

export async function start() {
  try {
    await listen('changed', () => void refresh());
    await listen<Page>('navigate', (e) => navigate(e.payload));
    await listen<{ done: number; total: number }>('import-progress', (e) =>
      setState({ importing: e.payload.done < e.payload.total ? e.payload : null }));
    await listen<UpdateStatus>('update', (e) => setState({ update: e.payload }));
    const [snapshot, environment, update] =
      await Promise.all([api.snapshot(), api.environment(), api.updateStatus()]);
    setState({ snapshot, environment, update });
  } catch (e) {
    setState({ startupError: String(e) });
  }
}
