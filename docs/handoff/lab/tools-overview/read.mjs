import { readFileSync } from 'node:fs';
const [file, least = '8'] = process.argv.slice(2), t = JSON.parse(readFileSync(file)).traceEvents, names = {};
for (const e of t) if (e.name === 'thread_name') names[`${e.pid}|${e.tid}`] = e.args.name;
for (const e of t) if (e.name === 'process_name') names[`p${e.pid}`] = e.args.name;
const start = Math.min(...t.filter((e) => e.ts > 0).map((e) => e.ts));
const big = t.filter((e) => e.ph === 'X' && e.dur > least * 1000 && !/RunTask|Receive mojo|ThreadPool/.test(e.name) && !/VSync/.test(names[`${e.pid}|${e.tid}`] ?? '')).sort((a, b) => a.ts - b.ts);
let same = ''; for (const e of big) { const line = [((e.ts - start) / 1000).toFixed(0).padStart(6), (e.dur / 1000).toFixed(1).padStart(7), (names[`p${e.pid}`] ?? '').slice(0, 9).padEnd(9), (names[`${e.pid}|${e.tid}`] ?? '').slice(0, 20).padEnd(20), e.name.slice(0, 60), JSON.stringify(e.args ?? {}).slice(0, 110)].join(' '); if (line !== same) console.log(line); same = line; }
const p = t.filter((e) => /PipelineReporter/.test(e.name)); console.log(p.length, JSON.stringify(p[4])?.slice(0, 400), JSON.stringify(p.find((e) => e.ph === 'e' || e.ph === 'E'))?.slice(0, 700));
