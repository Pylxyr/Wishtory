// node tasks.mjs <trace.json> [ms]   the main thread after the change: every task over 0.3 ms with what it is made of, as a tree of the larger parts
import { readFileSync } from 'node:fs';
const { traceEvents: ev } = JSON.parse(readFileSync(process.argv[2])), upTo = +(process.argv[3] ?? 60), min = +(process.argv[4] ?? 0.25);
const mark = ev.find((e) => e.name === 'change' && /user_timing/.test(e.cat)), key = (e) => `${e.pid}|${e.tid}`, main = key(mark);
const all = ev.filter((e) => e.ph === 'X' && key(e) === main && e.ts >= mark.ts - 5000 && e.ts < mark.ts + upTo * 1000 && e.dur >= min * 1000).sort((a, b) => a.ts - b.ts || b.dur - a.dur);
const open = [];
for (const e of all) { while (open.length && open.at(-1).ts + open.at(-1).dur <= e.ts) open.pop(); const d = e.args?.data ?? {}; if (!/^(ThreadControllerImpl::RunTask|SequenceManager|ThreadPool|Receive|SimpleWatcher|Connector)/.test(e.name) || open.length === 0) console.log(`${((e.ts - mark.ts) / 1000).toFixed(1).padStart(6)} ${'  '.repeat(open.length)}${e.name} ${(e.dur / 1000).toFixed(2)}${d.functionName ? ' ' + d.functionName : ''}${d.type ? ' ' + d.type : ''}${e.args?.elementCount ? ' elements ' + e.args.elementCount : ''}${e.args?.beginData?.dirtyObjects ? ` dirty ${e.args.beginData.dirtyObjects} of ${e.args.beginData.totalObjects}` : ''}`); open.push(e); }
