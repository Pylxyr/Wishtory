import { expect, test } from 'vitest';
import { backend } from './client';

test('manual copies keep all accounts through automatic saves and leave Undo available', async () => {
  await backend.setAccountNickname('genshin', '812345678', 'Traveler');
  await backend.importFile();
  const accounts = await backend.listAccounts();
  const earlier = await backend.listSafetyCopies();
  const undo = await backend.getLastImport();
  if (!undo) throw new Error('Expected an import to undo');
  const [first, second] = await Promise.all([backend.createSafetyCopy(), backend.createSafetyCopy()]);
  expect(first.id).not.toBe(second.id);
  expect(first).toMatchObject({ reason: 'manual', pulls: accounts.reduce((sum, a) => sum + a.pull_count, 0) });
  expect(await backend.listSafetyCopies()).toEqual(expect.arrayContaining([...earlier, first, second]));
  expect(await backend.getLastImport()).toEqual(undo);
  await backend.undoImport(undo.safety_copy_id);
  for (let i = 0; i < 6; i++) await backend.importFile();
  await backend.clearAllHistory();
  await expect(backend.createSafetyCopy()).rejects.toMatchObject({ code: 'other' });
  expect(await backend.listSafetyCopies()).toEqual(expect.arrayContaining([first, second]));
  await backend.restoreSafetyCopy(first.id);
  expect(await backend.listAccounts()).toEqual(accounts);
});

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
