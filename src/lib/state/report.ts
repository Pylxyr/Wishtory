import { errorDetails } from '../domain/error-details';
import { session } from './session.svelte';
import { startup } from './startup.svelte';

/** Puts what a report needs on the clipboard, without links or account numbers, and says whether that worked. `CopyDetails` is its button. */
export async function copyErrorDetails(problem: unknown): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(errorDetails(problem, { version: startup.version ?? '(version unknown)', page: session.page, game: session.game }));
    return true;
  } catch { return false; }
}
