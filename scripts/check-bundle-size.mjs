// Fails when the built interface has grown past its budget, gzipped. Run after `npm run build`.
//
//   node scripts/check-bundle-size.mjs [dist-dir]
//
// The limits are about 15% above what the build gave when they were set (2026-12-22). Raise one in the change
// that needs the room, so the growth is seen in review.
import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';

export const LIMITS = { '.js': 63_000, '.css': 11_400 };

/** Gzipped bytes of every file under `dir`/assets, added up per extension in `limits`. */
export async function bundleSizes(dir = 'dist', limits = LIMITS) {
  const sizes = Object.fromEntries(Object.keys(limits).map((extension) => [extension, 0]));
  for (const file of await readdir(join(dir, 'assets'))) {
    const extension = Object.keys(limits).find((e) => file.endsWith(e));
    if (extension) sizes[extension] += gzipSync(await readFile(join(dir, 'assets', file)), { level: 9 }).length;
  }
  return sizes;
}

/** One line per problem; a build with no file of a kind is a problem too, not a small build. */
export function overBudget(sizes, limits = LIMITS) {
  return Object.entries(limits).flatMap(([extension, limit]) => {
    if (sizes[extension] === 0) return [`No ${extension} file was found in the build.`];
    return sizes[extension] > limit ? [`The ${extension} files are ${sizes[extension]} bytes gzipped, over the limit of ${limit}.`] : [];
  });
}

if (import.meta.main) {
  const sizes = await bundleSizes(process.argv[2]);
  for (const [extension, size] of Object.entries(sizes)) console.log(`${extension}: ${size} bytes gzipped (limit ${LIMITS[extension]})`);
  const problems = overBudget(sizes);
  for (const problem of problems) console.error(problem);
  if (problems.length) process.exitCode = 1;
}
