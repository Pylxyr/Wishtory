// Gives the bundled catalog feeds the version numbers published for them, for a release (release.yml) and a
// build from source (packaging/linux/install.sh and the PKGBUILDs). The app prefers a downloaded feed whose
// version is not lower than the bundled one, so without this an old download wins over newer bundled data,
// and old bundled data numbered too high hides the real update. Rewrites catalog/*.json in place.
//
//   node scripts/stamp-catalog.mjs [catalog-dir] [--published <dir>]
//
// With --published the envelopes are read from <dir> (what fetch-published.sh downloaded, which stops the
// job when one is missing); without it they are downloaded from the catalog release.
//
// A feed that matches what is published takes the published version. One that differs and is newer gets one
// version more, as publishing does. One that differs and is older (an old tag, commit or checkout) is numbered
// below the published one, so that the app replaces it; where there is no number below (the published one is
// 1), the published document is bundled instead. Only signed envelopes are believed.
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

// Versions start at 1, so there is nothing below 1. An equal number would not do: the app takes an equal
// manifest as current and downloads nothing.
const below = (own, live) => Math.min(own, Math.max(1, live - 1));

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
    } else if (live[versionKey(live)] === 1) {
      feeds[name] = live;
    } else {
      // Older content: whatever its own number says, it must not pass for the published one.
      const key = versionKey(live);
      feeds[name] = { ...local[name], [key]: below(local[name][key], live[key]) };
      allCurrent = false;
    }
  }
  const live = published.manifest;
  // A manifest may only take the published number when no feed it names is older than the published one.
  // The same for the manifest: at number 1 the published release is bundled whole.
  if (live?.manifest_version === 1 && !allCurrent && FEEDS.every((name) => published[name])) {
    return { ...Object.fromEntries(FEEDS.map((name) => [name, published[name]])), manifest: { ...live, changes: [] } };
  }
  if (!live || !allCurrent) {
    const manifest = syncComponents(local.manifest, feeds);
    if (live) manifest.manifest_version = below(manifest.manifest_version, live.manifest_version);
    return { ...feeds, manifest };
  }
  const built = buildManifest({ published: live, publishedFeeds: published, newFeeds: feeds, floor: local.manifest.manifest_version });
  const manifest = built.publish ? built.doc : { ...live, components: built.doc.components };
  return { ...feeds, manifest: { ...manifest, changes: [] } };
}

async function readDownloaded(dir, name) {
  try {
    return await readFile(join(dir, `${name}.envelope.json`), 'utf8');
  } catch (error) {
    if (error.code === 'ENOENT') return null;
    throw error;
  }
}

async function download(name) {
  const { response, body } = await fetchRetry(`${BASE}/${name}.envelope.json`, {}, { read: (r) => r.text() });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`The download of ${name} failed with status ${response.status}.`);
  return body;
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  const at = args.indexOf('--published');
  const publishedDir = at >= 0 ? args.splice(at, 2)[1] : null;
  if (publishedDir === undefined) throw new Error('--published needs a folder.');
  const dir = args[0] ?? 'catalog';
  const pinned = await readFile(join(dir, 'catalog-public-key.txt'), 'utf8');
  const local = {};
  const published = {};
  for (const name of [...FEEDS, 'manifest']) {
    local[name] = JSON.parse(await readFile(join(dir, `${name}.json`), 'utf8'));
    const envelope = publishedDir ? await readDownloaded(publishedDir, name) : await download(name);
    if (envelope !== null) published[name] = openEnvelope(envelope, pinned);
  }
  // Everything is read before anything is written, so a failure leaves the folder as it was.
  const next = stamp(local, published);
  for (const [name, doc] of Object.entries(next)) await writeFile(join(dir, `${name}.json`), `${JSON.stringify(doc)}\n`);
  console.log(`Bundled catalog versions: ${FEEDS.map((n) => `${n} ${next[n][versionKey(next[n])]}`).join(', ')}.`);
}
