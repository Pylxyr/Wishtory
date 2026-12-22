// Gives the bundled catalog feeds the version numbers published for them, for a build from source
// (packaging/linux/install.sh and the PKGBUILDs; release.yml does the same with the GitHub CLI). The app
// prefers a downloaded feed whose version is not lower than the bundled one, so without this an old
// download wins over newer bundled data. Rewrites catalog/*.json in place.
//
//   node scripts/stamp-catalog.mjs [catalog-dir]
//
// A feed that matches what is published takes the published version. One that differs and is newer gets one
// version more, as a release does. One that differs and is older (an old tag or checkout) is left alone, so
// that the app replaces it with the published one. Only signed envelopes are believed.
import { createPublicKey, verify } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { buildManifest } from './changelog.mjs';
import { fetchRetry } from './net.mjs';
import { prepare, versionKey } from './prepare-catalog.mjs';
import { syncComponents } from './sync-manifest.mjs';

const BASE = 'https://github.com/Pylxyr/Wishtory/releases/download/catalog-v1';
const FEEDS = ['catalog', 'banners', 'rules'];

/** The document inside an envelope, after checking its signature against the pinned keys (one per line). */
export function openEnvelope(text, pinned) {
  const envelope = JSON.parse(text);
  const payload = Buffer.from(envelope.payload, 'base64');
  const signature = Buffer.from(envelope.signature, 'base64');
  const keys = pinned.split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#'));
  const signed = keys.some((raw) => {
    const der = Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), Buffer.from(raw, 'base64')]);
    return verify(null, payload, createPublicKey({ key: der, format: 'der', type: 'spki' }), signature);
  });
  if (!signed) throw new Error('A published file does not carry a valid signature.');
  return JSON.parse(payload);
}

/** The bundled documents to write. `local` has the four; `published` any of them. */
export function stamp(local, published) {
  const feeds = {};
  let allCurrent = true;
  for (const name of FEEDS) {
    feeds[name] = local[name];
    const live = published[name];
    if (!live) {
      allCurrent = false;
      continue;
    }
    const result = prepare(local[name], live);
    if (!result.publish) feeds[name] = result.doc;
    else if (Date.parse(local[name].generated_at) > Date.parse(live.generated_at)) {
      // Keeps the file's own date: it was not published now.
      feeds[name] = { ...result.doc, generated_at: local[name].generated_at };
    } else if (local[name][versionKey(live)] < live[versionKey(live)]) allCurrent = false;
  }
  const live = published.manifest;
  // A manifest may only take the published number when no feed it names is older than the published one.
  if (!live || !allCurrent) return { ...feeds, manifest: syncComponents(local.manifest, feeds) };
  const built = buildManifest({ published: live, publishedFeeds: published, newFeeds: feeds, floor: local.manifest.manifest_version });
  const manifest = built.publish ? built.doc : { ...live, components: built.doc.components };
  return { ...feeds, manifest: { ...manifest, changes: [] } };
}

async function download(name) {
  const { response, body } = await fetchRetry(`${BASE}/${name}.envelope.json`, {}, { read: (r) => r.text() });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`The download of ${name} failed with status ${response.status}.`);
  return body;
}

if (import.meta.main) {
  const dir = process.argv[2] ?? 'catalog';
  const pinned = await readFile(join(dir, 'catalog-public-key.txt'), 'utf8');
  const local = {};
  const published = {};
  for (const name of [...FEEDS, 'manifest']) {
    local[name] = JSON.parse(await readFile(join(dir, `${name}.json`), 'utf8'));
    const envelope = await download(name);
    if (envelope !== null) published[name] = openEnvelope(envelope, pinned);
  }
  // Everything is read before anything is written, so a failure leaves the folder as it was.
  const next = stamp(local, published);
  for (const [name, doc] of Object.entries(next)) await writeFile(join(dir, `${name}.json`), `${JSON.stringify(doc)}\n`);
  console.log(`Bundled catalog versions: ${FEEDS.map((n) => `${n} ${next[n][versionKey(next[n])]}`).join(', ')}.`);
}
