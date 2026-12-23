import test from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync, sign } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { openEnvelope, stamp } from './stamp-catalog.mjs';

const at = (day) => `2026-12-${day}T00:00:00Z`;
const feeds = (version, day, extra = []) => ({
  catalog: { schema_version: 1, catalog_version: version, generated_at: at(day), items: [...extra] },
  banners: { schema_version: 1, banners_version: version, generated_at: at(day), banners: [] },
  rules: { schema_version: 1, rules_version: version, generated_at: at(day), games: {} },
  manifest: { schema_version: 1, manifest_version: version, generated_at: at(day), components: { catalog: version, banners: version, rules: version }, changes: [] },
});

test('data that matches what is published takes the published versions', () => {
  const published = feeds(9, '10');
  const out = stamp(feeds(2, '05'), published);
  assert.equal(out.catalog.catalog_version, 9);
  assert.equal(out.manifest.manifest_version, 9);
  assert.deepEqual(out.manifest.components, { catalog: 9, banners: 9, rules: 9 });
  assert.equal(out.manifest.generated_at, at('10'));
});

test('newer data gets one version more, so an older download does not win', () => {
  const item = { game: 'nap', id: '1', name: 'New', rarity: 5, kind: 'weapon' };
  const out = stamp(feeds(2, '20', [item]), feeds(9, '10'));
  assert.equal(out.catalog.catalog_version, 10);
  assert.equal(out.catalog.generated_at, at('20'));
  assert.equal(out.manifest.components.catalog, 10);
  assert.equal(out.manifest.manifest_version, 10);
});

test('older data is left alone, and the manifest keeps its own number', () => {
  const item = { game: 'nap', id: '1', name: 'Old', rarity: 5, kind: 'weapon' };
  const out = stamp(feeds(2, '01', [item]), feeds(9, '10'));
  assert.equal(out.catalog.catalog_version, 2);
  assert.equal(out.manifest.manifest_version, 2);
  assert.deepEqual(out.manifest.components, { catalog: 2, banners: 9, rules: 9 });
});

test('older data never keeps a number that belongs to other published content', () => {
  const item = { game: 'nap', id: '1', name: 'Old', rarity: 5, kind: 'weapon' };
  for (const version of [9, 12]) {
    const out = stamp(feeds(version, '01', [item]), feeds(9, '10'));
    assert.equal(out.catalog.catalog_version, 8, `own number ${version}`);
    assert.equal(out.manifest.components.catalog, 8);
    assert.equal(out.manifest.manifest_version, 8);
  }
});

test('with nothing below the published number, the published files themselves are bundled', () => {
  const item = { game: 'nap', id: '1', name: 'Old', rarity: 5, kind: 'weapon' };
  const published = feeds(1, '10');
  // An equal number would not do: the app takes an equal manifest as current and downloads nothing.
  for (const version of [1, 4]) assert.deepEqual(stamp(feeds(version, '01', [item]), published), published);
  // Only the manifest has no number below it.
  const later = { ...feeds(5, '10'), manifest: { ...published.manifest, components: { catalog: 5, banners: 5, rules: 5 } } };
  assert.deepEqual(stamp(feeds(3, '01', [item]), later), later);
});

test('the release build reads the downloaded files, and believes only signed ones', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'stamp-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const [catalogDir, publishedDir] = [join(root, 'catalog'), join(root, 'published')];
  await mkdir(catalogDir);
  await mkdir(publishedDir);
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  await writeFile(join(catalogDir, 'catalog-public-key.txt'), publicKey.export({ format: 'der', type: 'spki' }).subarray(-32).toString('base64'));
  const item = { game: 'nap', id: '1', name: 'Old', rarity: 5, kind: 'weapon' };
  // A release from an older commit, after a catalog update was published.
  const local = feeds(9, '01', [item]);
  const envelope = (doc) => {
    const payload = Buffer.from(JSON.stringify(doc));
    return JSON.stringify({ payload: payload.toString('base64'), signature: sign(null, payload, privateKey).toString('base64') });
  };
  for (const [name, doc] of Object.entries(feeds(9, '10'))) {
    await writeFile(join(catalogDir, `${name}.json`), JSON.stringify(local[name]));
    await writeFile(join(publishedDir, `${name}.envelope.json`), envelope(doc));
  }
  const script = fileURLToPath(new URL('./stamp-catalog.mjs', import.meta.url));
  const run = () => spawnSync(process.execPath, [script, catalogDir, '--published', publishedDir], { encoding: 'utf8' });
  const written = async () => JSON.parse(await readFile(join(catalogDir, 'catalog.json'), 'utf8'));
  const first = run();
  assert.equal(first.status, 0, first.stderr);
  assert.equal((await written()).catalog_version, 8);

  await writeFile(join(publishedDir, 'rules.envelope.json'), JSON.stringify({ payload: Buffer.from('{}').toString('base64'), signature: 'AAAA' }));
  await writeFile(join(catalogDir, 'catalog.json'), JSON.stringify(local.catalog));
  const forged = run();
  assert.notEqual(forged.status, 0);
  assert.match(forged.stderr, /signature/);
  assert.equal((await written()).catalog_version, 9, 'nothing is written');
});

test('release.yml stamps with this script, from what fetch-published.sh downloaded', async () => {
  const workflow = await readFile(new URL('../.github/workflows/release.yml', import.meta.url), 'utf8');
  assert.match(workflow, /bash scripts\/fetch-published\.sh published\n\s+node scripts\/stamp-catalog\.mjs catalog --published published\n/);
  assert.doesNotMatch(workflow, /prepare-catalog\.mjs/);
});

test('nothing published leaves everything as it is', () => {
  assert.deepEqual(stamp(feeds(2, '01'), {}), feeds(2, '01'));
});

test('only a signature by a pinned key is believed', () => {
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  const raw = publicKey.export({ format: 'der', type: 'spki' }).subarray(-32).toString('base64');
  const payload = Buffer.from('{"a":1}');
  const envelope = JSON.stringify({ payload: payload.toString('base64'), signature: sign(null, payload, privateKey).toString('base64') });
  assert.deepEqual(openEnvelope(envelope, `# key\n${raw}\n`), { a: 1 });
  const forged = JSON.stringify({ ...JSON.parse(envelope), payload: Buffer.from('{"a":2}').toString('base64') });
  assert.throws(() => openEnvelope(forged, raw), /signature/);
});
