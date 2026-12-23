// Decides whether a catalog file needs publishing and sets its version, so nobody bumps versions by hand.
//
//   node scripts/prepare-catalog.mjs <feed.json> <out.json> [published.envelope.json] [--force] [--stamp]
//        [--allow-missing] [--manifest <published manifest envelope>] [--feed-min <number>]
//
// With --allow-missing and no published envelope, the release lost this file (a failed upload): the version
// must be above the last one published, which the published manifest names, or else --feed-min gives it.
//
// Prints `publish` and writes <out.json> when the content differs from what is published now (the
// version becomes one more than the published one, if the file's own version is not already higher),
// or `skip` when nothing changed. Works for the item catalog (catalog_version), the banner list
// (banners_version) and the pity rules (rules_version).
//
// With --stamp <out.json> is written either way: the document as it is (or will be) published, so
// a release build can bundle files whose version numbers match the signed feed. The app prefers a
// cached feed over the bundled one when its version is not lower, so a bundled file that kept an
// old version number would lose to older cached content after an upgrade.
import { readFile, writeFile } from 'node:fs/promises';

export function versionKey(doc) {
  if (Number.isSafeInteger(doc.catalog_version) && Array.isArray(doc.items)) return 'catalog_version';
  if (Number.isSafeInteger(doc.banners_version) && Array.isArray(doc.banners)) return 'banners_version';
  if (Number.isSafeInteger(doc.rules_version) && doc.games && typeof doc.games === 'object') return 'rules_version';
  throw new Error('This is not an item catalog, a banner list or a rule set.');
}

// Everything except the version and the timestamp, which are the only things this script sets.
const content = (doc, key) => JSON.stringify({ ...doc, [key]: 0, generated_at: '' });

const NAMES = { catalog_version: 'catalog', banners_version: 'banners', rules_version: 'rules' };

/** The lowest version a file the release lost may be published as. */
export function lowestForMissing(doc, manifest, feedMin) {
  const name = NAMES[versionKey(doc)];
  const last = manifest?.components?.[name];
  if (Number.isSafeInteger(last)) return last + 1;
  if (/^[1-9][0-9]*$/.test(feedMin ?? '')) return Number(feedMin);
  throw new Error(`The release lacks ${name} and nothing published says its last version. Give the lowest number it may have as feed_min.`);
}

export function prepare(doc, published, { now = new Date(), force = false, minimum } = {}) {
  const key = versionKey(doc);
  if (!published && minimum) return { publish: true, doc: { ...doc, [key]: Math.max(doc[key], minimum), generated_at: now.toISOString() } };
  if (!published) return { publish: true, doc };
  if (versionKey(published) !== key) throw new Error('The published file is a different kind of catalog.');
  if (!force && content(doc, key) === content(published, key)) return { publish: false, doc: published };
  return {
    publish: true,
    doc: { ...doc, [key]: Math.max(doc[key], published[key] + 1), generated_at: now.toISOString() },
  };
}

export function readEnvelope(text) {
  const envelope = JSON.parse(text);
  return JSON.parse(Buffer.from(envelope.payload, 'base64').toString('utf8'));
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  const option = (name) => {
    const at = args.indexOf(name);
    return at >= 0 ? args.splice(at, 2)[1] : undefined;
  };
  const manifestPath = option('--manifest');
  const feedMin = option('--feed-min');
  const force = args.includes('--force');
  const stamp = args.includes('--stamp');
  const [input, output, envelopePath] = args.filter((a) => !a.startsWith('--'));
  if (!input || !output) throw new Error('Usage: prepare-catalog.mjs <feed.json> <out.json> [published.envelope.json] [--force] [--stamp]');
  const doc = JSON.parse(await readFile(input, 'utf8'));
  const published = envelopePath ? readEnvelope(await readFile(envelopePath, 'utf8')) : null;
  let minimum;
  if (!published && args.includes('--allow-missing')) {
    const manifest = manifestPath ? readEnvelope(await readFile(manifestPath, 'utf8')) : null;
    minimum = lowestForMissing(doc, manifest, feedMin);
  }
  const result = prepare(doc, published, { force, minimum });
  if (result.publish || stamp) await writeFile(output, `${JSON.stringify(result.doc)}\n`);
  console.log(result.publish ? 'publish' : 'skip');
}
