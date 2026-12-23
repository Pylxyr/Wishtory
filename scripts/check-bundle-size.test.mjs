import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { bundleSizes, overBudget } from './check-bundle-size.mjs';

test('sizes are added up per kind and compared with the limits', async (t) => {
  const dir = await mkdtemp(join(tmpdir(), 'bundle-'));
  t.after(() => rm(dir, { recursive: true, force: true }));
  await mkdir(join(dir, 'assets'));
  for (const name of ['a.js', 'b.js', 'c.css', 'font.woff2']) await writeFile(join(dir, 'assets', name), 'x'.repeat(100));
  const limits = { '.js': 1000, '.css': 1000 };
  const sizes = await bundleSizes(dir, limits);
  assert.ok(sizes['.js'] > sizes['.css'] && sizes['.css'] > 0);
  assert.deepEqual(overBudget(sizes, limits), []);
  assert.match(overBudget(sizes, { '.js': 1, '.css': 1000 }).join(), /\.js files/);
  assert.match(overBudget({ '.js': 0, '.css': 5 }, limits).join(), /No \.js file/);
});
