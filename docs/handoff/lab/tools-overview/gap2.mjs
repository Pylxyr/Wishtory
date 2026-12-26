// node gap2.mjs trace at long   what ran in that gap (ms after the key)
import { readFileSync } from 'node:fs';
const [file, at, long] = process.argv.slice(2), t = JSON.parse(readFileSync(file)).traceEvents, names = {};
for (const e of t) if (e.name === 'thread_name') names[`${e.pid}|${e.tid}`] = e.args.name;
const zero = t.find((e) => e.name === 'begin-step')?.ts ?? t.find((e) => e.name === 'EventDispatch' && /keydown|click/.test(e.args?.data?.type))?.ts, from = zero + at * 1000, to = from + long * 1000;
const seen = new Set();
for (const e of t.filter((e) => e.ph === 'X' && e.dur > 2500 && e.ts < to && e.ts + e.dur > from && !/VSync|RunTask|Receive mojo|ThreadControllerImpl|RunWorkerTask|ThreadPool_/.test(e.name)).sort((a, b) => a.ts - b.ts)) { const id = `${e.tid}${Math.round(e.ts / 700)}${Math.round(e.dur / 700)}`; if (seen.has(id)) continue; seen.add(id); console.log(((e.ts - zero) / 1000).toFixed(0).padStart(6), (e.dur / 1000).toFixed(1).padStart(6), (names[`${e.pid}|${e.tid}`] ?? '').slice(0, 20).padEnd(20), e.name.slice(0, 55), JSON.stringify(e.args).slice(0, 150)); }
