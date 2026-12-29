import { useState } from 'react';
import { api } from '../../services/api';
import { getState, run, setState } from '../../stores/app';
import type { Wallpaper } from '../../types';
import { titleOf } from '../../lib/format';
import { Confirm } from '../common/controls';

/** Confirmation before a wallpaper leaves the library. */
export function useRemoval() {
  const [target, setTarget] = useState<Wallpaper | null>(null);
  const dialog = target && (
    <Confirm
      title="Remove from library?" action="Remove"
      text={`“${titleOf(target)}” is removed from your library and playlists. The file on your PC is not deleted.`}
      onClose={() => setTarget(null)}
      onConfirm={() => {
        if (getState().detailsId === target.id) setState({ detailsId: null });
        void run(api.remove([target.id]));
      }}
    />
  );
  return { ask: setTarget, dialog };
}
