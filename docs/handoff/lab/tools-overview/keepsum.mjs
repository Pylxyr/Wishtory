// late frames inside the first 350 ms of a change, by build and kind; what comes later has nothing to do with the change
import { readFileSync } from 'node:fs';
let build = ''; const sum = {};
for (const line of process.argv.slice(2).flatMap((f) => readFileSync(f, 'utf8').split('\n'))) {
  build = line.match(/^== \d+ (\w+)/)?.[1] ?? build; const m = line.match(/^start (\d): (\d+) changes.*?: ?(.*)$/); if (!m) continue;
  for (const kind of ['pool', 'game']) { const r = (sum[`${build} ${kind}`] ??= { changes: 0, late: 0, first: 0, worst: 0 }); r.changes += kind === 'pool' ? 4 : 9;
    for (const part of m[3].split(' | ').filter((p) => p.startsWith(kind))) { const f = part.split(' ').slice(1).map((x) => x.match(/^(-?\d+):(\d+)$/)).filter(Boolean).map((x) => [+x[1], +x[2]]).filter(([at]) => at < 350); if (f.length) { r.late++; if (f[0][0] < 25) r.first++; r.worst = Math.max(r.worst, ...f.map((x) => x[1])); } } }
}
console.table(sum);
