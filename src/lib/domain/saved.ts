import type { ImportSummary } from '../backend/types.gen';
import { plural } from './format';

/** The file gives no count for pulls already saved. Even with no new pulls it may have filled in details. */
export function importWords({ added, skipped, safety_copy_id }: ImportSummary) {
  const headline = added ? `${plural(added, 'pull')} added` : 'No new pulls';
  const detail = skipped ? `${plural(skipped, 'pull')} ${skipped === 1 ? 'was' : 'were'} left out.`
    : added ? 'Pulls you already had are kept once.'
    : safety_copy_id ? 'Wishtory updated your saved history.' : 'Every pull in the file was already saved.';
  return { headline, detail };
}
