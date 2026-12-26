// node gap.mjs trace least   what every thread did around the longest gap between frames of the page
import { readFileSync } from 'node:fs';
const [file, least = '3'] = process.argv.slice(2), t = JSON.parse(readFileSync(file)).traceEvents, names = {};
for (const e of t) if (e.name === 'thread_name') names[`${e.pid}|${e.tid}`] = e.args.name;
const raf = t.filter((e) => e.name === 'FireAnimationFrame').map((e) => e.ts).sort((a, b) => a - b), key = t.find((e) => e.name === 'EventDispatch' && e.args?.data?.type === 'keydown')?.ts ?? raf[0];
const gaps = raf.slice(1).map((v, i) => [raf[i], v - raf[i]]).filter(([, d]) => d > 22000);
console.log('gaps after the key', gaps.map(([s, d]) => `${((s - key) / 1000).toFixed(0)}:${(d / 1000).toFixed(0)}`).join(' '));
const from = key - 5000, to = key + 330000;
const list = t.filter((e) => e.ph === 'X' && e.dur > least * 1000 && e.ts > from && e.ts < to && !/RunTask|Receive mojo|ThreadPool|RunWorkerTask$/.test(e.name) && !/VSync/.test(names[`${e.pid}|${e.tid}`] ?? '')).sort((a, b) => a.ts - b.ts);
const seen = new Set();
for (const e of list) { const th = names[`${e.pid}|${e.tid}`] ?? '', id = `${th}${Math.round(e.ts / 500)}${Math.round(e.dur / 500)}`; if (seen.has(id)) continue; seen.add(id); console.log(((e.ts - key) / 1000).toFixed(1).padStart(7), (e.dur / 1000).toFixed(1).padStart(6), th.slice(0, 22).padEnd(22), e.name.slice(0, 50), JSON.stringify(e.args ?? {}).slice(0, 90)); }
