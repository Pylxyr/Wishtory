import { asError, backend } from '../../lib/backend/client';
import type { ApiError, ImportProgress, ImportSummary } from '../../lib/backend/types.gen';
import { library } from '../../lib/state';

type Operation =
  | { kind: 'idle' | 'choosing' | 'cancelled' | 'complete' }
  | { kind: 'failed'; error: ApiError }
  | (Extract<ImportProgress, { kind: 'reading' }> & { cancel: 'available' | 'requested' | 'failed' })
  | Extract<ImportProgress, { kind: 'saving' }>;

/** The page can go away while the picker, reader or a cancellation request is still open. */
class FileImport {
  operation = $state.raw<Operation>({ kind: 'idle' });
  last = $state.raw<ImportSummary | null>(null);
  busy = $derived(['choosing', 'reading', 'saving'].includes(this.operation.kind));

  async choose() {
    if (this.busy) return;
    this.operation = { kind: 'choosing' };
    let started = false;
    let result: ImportSummary | null;
    try {
      result = await backend.importFile(progress => {
        started = true;
        const previous = this.operation;
        this.operation = progress.kind === 'saving' ? progress : {
          ...progress, cancel: previous.kind === 'reading' ? previous.cancel : 'available'
        };
      });
    } catch (e) {
      this.operation = { kind: 'failed', error: asError(e) };
      return;
    }
    // Only the command's answer decides what happened, even after a click on Cancel.
    if (!result) {
      this.operation = { kind: started ? 'cancelled' : 'idle' };
      return;
    }
    this.last = result;
    this.operation = { kind: 'complete' };
    await library.reload();
  }

  async cancel() {
    const reading = this.operation;
    if (reading.kind !== 'reading' || reading.cancel === 'requested') return;
    this.operation = { ...reading, cancel: 'requested' };
    try {
      await backend.cancelImport(reading.id);
    } catch {
      // A delayed answer must not disturb saving, the result, or another file.
      const current = this.operation;
      if (current.kind === 'reading' && current.id === reading.id) this.operation = { ...current, cancel: 'failed' };
    }
  }
}

export const importing = new FileImport();
