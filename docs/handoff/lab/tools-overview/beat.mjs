// node beat.mjs <trace> [ms]   the beat of the renderer: main frames, the tasks on the main thread over 0.4 ms, and what the compositor decided, after the change
import { readFileSync } from 'node:fs';
const { traceEvents: ev } = JSON.parse(readFileSync(process.argv[2])), upTo = +(process.argv[3] ?? 60), mark = ev.find((e) => e.name === 'change' && /user_timing/.test(e.cat));
const names = new Map(ev.filter((e) => e.name === 'thread_name').map((e) => [`${e.pid}|${e.tid}`, e.args.name])), seen = [];
for (const e of ev) { if (e.pid !== mark.pid || e.ts < mark.ts - 3000 || e.ts > mark.ts + upTo * 1000) continue; const t = names.get(`${e.pid}|${e.tid}`) ?? '', at = ((e.ts - mark.ts) / 1000).toFixed(1).padStart(6), d = e.dur ? (e.dur / 1000).toFixed(1) : '';
  if (t === 'CrRendererMain' && e.ph === 'X' && ((e.name === 'RunTask' && e.dur > 400) || /BeginMainFrame|TimerFire|FireAnimationFrame|MajorGC|MinorGC|V8.GC|BlinkGC|CppGC|ViewTransition/.test(e.name))) seen.push([e.ts, `${at} main ${e.name} ${d}`]);
  if (t === 'Compositor' && /ScheduledAction|BeginImplFrame|BeginFrameDropped|MissedBegin|Activate|ReadyTo|SendBeginMainFrame|NotifyReady|Commit|DidNot|Deadline|Defer|Pending/.test(e.name)) seen.push([e.ts, `${at}        comp ${e.name} ${d} ${JSON.stringify(e.args ?? {}).slice(0, 90)}`]); }
console.log(seen.sort((a, b) => a[0] - b[0]).map(([, s]) => s).join('\n'));
