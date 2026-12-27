import { expect, test } from 'vitest';
import { backend } from './client';

test('a page can cancel from a live count and a late click cannot stop its retry', async () => {
  await backend.importFile();
  const before = await backend.getLastImport();
  expect(before).toBeTruthy();
  let stopped = 0;
  let request: Promise<boolean> | undefined;
  const result = await backend.importFile(event => {
    if (event.kind === 'reading' && event.rows > 0 && !request) {
      stopped = event.id;
      request = backend.cancelImport(event.id);
    }
  });
  expect(result).toBeNull();
  expect(await request).toBe(true);
  expect(await backend.getLastImport()).toEqual(before);

  let late: Promise<boolean> | undefined;
  const retry = await backend.importFile(event => {
    if (event.kind === 'reading') late ??= backend.cancelImport(stopped);
  });
  expect(await late).toBe(false);
  expect(retry?.added).toBeGreaterThan(0);
});
