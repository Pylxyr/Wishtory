// A short name for what a catalog proposal would change, so a proposal a person closed is recognised when the
// next daily run builds it again. Version numbers and timestamps differ on every run and are left out, and only
// the differences from main count, so an unrelated change on main does not make an old proposal look new.
//
//   node scripts/candidate-fingerprint.mjs <main-dir> <candidate-dir>
//
// Both folders are laid out like the repository.
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';

const FILES = ['catalog/catalog.json', 'catalog/banners.json', 'catalog/rules.json', 'src/data/icons.json'];

// The file's entries by name: items, banners, or for the other files each key of each section.
function entries(doc) {
  if (doc.items) return new Map(doc.items.map((i) => [`${i.game}:${i.id}`, JSON.stringify(i)]));
  if (doc.banners) return new Map(doc.banners.map((b) => [b.id, JSON.stringify(b)]));
  const out = new Map();
  for (const [section, value] of Object.entries(doc)) {
    if (['schema_version', 'rules_version', 'generated_at'].includes(section)) continue;
    for (const [key, entry] of Object.entries(value)) out.set(`${section}:${key}`, JSON.stringify(entry));
  }
  return out;
}

export function changedEntries(before, after) {
  const old = entries(before);
  const next = entries(after);
  const out = [];
  for (const [key, value] of next) if (old.get(key) !== value) out.push(`${key} ${value}`);
  for (const key of old.keys()) if (!next.has(key)) out.push(`${key} removed`);
  return out.sort();
}

export async function fingerprint(mainDir, candidateDir) {
  const hash = createHash('sha256');
  for (const file of FILES) {
    const [before, after] = await Promise.all([mainDir, candidateDir].map(async (dir) => JSON.parse(await readFile(join(dir, file), 'utf8'))));
    hash.update(JSON.stringify([file, changedEntries(before, after)]));
  }
  return hash.digest('hex').slice(0, 32);
}

if (import.meta.main) {
  const [mainDir, candidateDir] = process.argv.slice(2);
  if (!mainDir || !candidateDir) throw new Error('Usage: candidate-fingerprint.mjs <main-dir> <candidate-dir>');
  console.log(await fingerprint(mainDir, candidateDir));
}
