import type { PageId } from '../lib/domain/pages';
import { catalog, prefs } from '../lib/state';

/** Why an app page wants to be looked at, as words for its dot; null when it does not. */
export function appNotes(): Partial<Record<PageId, string | null>> {
  const waiting = catalog.status?.waiting;
  return {
    settings: waiting && !waiting.dismissed ? 'A catalog update is waiting for your review' : null,
    about: prefs.appUpdate?.available ? `Wishtory ${prefs.appUpdate.latest} is available` : null
  };
}
