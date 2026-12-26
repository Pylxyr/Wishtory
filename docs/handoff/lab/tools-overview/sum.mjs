// node sum.mjs <pools|games> <size> : the runs of cost.mjs by build, all changes together
import { readdirSync, readFileSync } from 'node:fs';
const [, , what, size] = process.argv, by = {};
for (const f of readdirSync('e2e/out').filter((x) => x.startsWith('cost-') && x.endsWith(`-${what}.json`) && x.includes(size))) { const build = f.split('-')[1]; (by[build] ??= []).push(...JSON.parse(readFileSync('e2e/out/' + f))); }
const mid = (l) => l.sort((a, b) => a - b)[Math.floor(l.length / 2)];
console.table(Object.fromEntries(Object.entries(by).map(([k, l]) => [k + ` n=${l.length}`, Object.fromEntries(['script', 'style', 'layout', 'paint', 'layers', 'first', 'longest', 'decode', 'raster', 'gpu', 'gpuLongest'].filter((m) => l[0][m] !== undefined).map((m) => [m, `${mid(l.map((x) => x[m])).toFixed(1)} (${Math.max(...l.map((x) => x[m])).toFixed(1)})`]).concat([['dropped', l.reduce((a, x) => a + x.dropped, 0)]]))])));
