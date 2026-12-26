// node threads.mjs <trace.json> [ms] [min ms]   what the longest things on every thread were after the change, in order of time
import { readFileSync } from 'node:fs';
const { traceEvents: ev } = JSON.parse(readFileSync(process.argv[2])), upTo = +(process.argv[3] ?? 120), min = +(process.argv[4] ?? 2);
const mark = ev.find((e) => e.name === 'change' && /user_timing/.test(e.cat)), names = new Map(ev.filter((e) => e.name === 'thread_name').map((e) => [`${e.pid}|${e.tid}`, e.args.name])), procs = new Map(ev.filter((e) => e.name === 'process_name').map((e) => [e.pid, e.args.name]));
const dull = /^(ThreadControllerImpl|Edge_RunTask|SequenceManager|ThreadPool_|Receive|SimpleWatcher|Connector|RunTask|LocalFrameView::(performLayout|RunStyleAndLayoutLifecyclePhases)|BlinkScheduler)/;
const list = ev.filter((e) => e.ph === 'X' && e.dur >= min * 1000 && e.ts + e.dur > mark.ts && e.ts < mark.ts + upTo * 1000 && !dull.test(e.name)).sort((a, b) => a.ts - b.ts);
for (const e of list) { const k = `${e.pid}|${e.tid}`, d = e.args?.data ?? {}; console.log(`${((e.ts - mark.ts) / 1000).toFixed(1).padStart(7)} ${(e.dur / 1000).toFixed(1).padStart(6)}  ${(procs.get(e.pid) ?? '').slice(0, 9).padEnd(9)} ${(names.get(k) ?? k).slice(0, 24).padEnd(24)} ${e.name} ${d.functionName ?? ''} ${JSON.stringify(e.args ?? {}).slice(0, 110)}`); }
