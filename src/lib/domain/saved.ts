import type { ImportSummary } from '../backend/types.gen';
import { plural } from './format';

/** The core counts usable accounts. It does not count how many pulls were already saved. */
export function importWords({ accounts, added, skipped, safety_copy_id, warnings }: ImportSummary) {
  const omitted = skipped ? `${plural(skipped, 'pull')} ${skipped === 1 ? 'was' : 'were'} left out.` : '';
  if (added) return outcome(`${plural(added, 'pull')} added`, omitted || 'Pulls you already had are kept once.');

  // A file can update existing pulls without adding any, even when some rows had to be skipped.
  if (safety_copy_id !== null) return outcome('History updated', omitted ? `No new pulls. ${omitted}` : 'No new pulls.');
  if (skipped) return outcome('No new pulls', omitted, 'info');
  if (accounts) return outcome('No new pulls', 'Every pull in the file was already saved.');

  // The reader supplies the empty-file explanation and the next step in its warnings.
  // Announce the short explanation without reading the list aloud or printing it twice.
  const empty = outcome('Nothing was changed', 'This file has no pulls.', 'info');
  return warnings.length ? { ...empty, detail: '' } : empty;
}

function outcome(headline: string, detail: string, kind: 'ok' | 'info' = 'ok') {
  return { kind, headline, detail, status: `${headline}. ${detail}` };
}
