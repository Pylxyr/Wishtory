import test from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync, sign } from 'node:crypto';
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
