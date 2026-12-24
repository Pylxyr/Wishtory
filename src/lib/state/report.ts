import { errorDetails } from '../domain/error-details';
import { session } from './session.svelte';
import { startup } from './startup.svelte';
import { toasts } from './toasts.svelte';

/** For a "Copy error details" button: puts what a report needs on the clipboard, without links or account numbers. */
export async function copyErrorDetails(problem: unknown): Promise<void> {
  try {
    await navigator.clipboard.writeText(errorDetails(problem, { version: startup.version ?? '(version unknown)', page: session.page, game: session.game }));
    toasts.ok('Error details copied.');
  } catch {
    toasts.error({ code: 'file', message: 'The details could not be copied. Try again.' });
  }
}
