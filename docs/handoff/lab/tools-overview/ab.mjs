// what the logs of the two builds say, side by side: by kind of step, dropped frames, late ones, the slowest and the 99 %
import { readdirSync, readFileSync } from 'node:fs';
const table = {};
for (const file of readdirSync('e2e/out').filter((f) => /^ab-\d+-/.test(f)).sort()) {
  const [, n, build, mode] = file.match(/^ab-(\d+)-(\w+)-(\w+)\.log$/);
  for (const line of readFileSync('e2e/out/' + file, 'utf8').split('\n')) {
    const m = line.match(/^(at rest|pool \d|game \d|pointer moves|window \w+)(?: round (\d))?\s+n\s+(\d+)\s+median ([\d.]+)\s+99% ([\d.]+)\s+worst ([\d.]+)\s+late (\d+)\s+long (\S+)\s+(.*)$/); if (!m) continue;
    const kind = m[1].replace(/ \d$/, '') + (m[2] ? (m[2] === '1' ? ' first' : ' again') : ''), states = JSON.parse(m[9]);
    const row = ((table[mode] ??= {})[kind] ??= {})[build] ??= { frames: 0, late: 0, dropped: 0, worst: [], p99: [], median: [] };
    row.frames += +m[3]; row.late += +m[7]; row.dropped += states['DROPPED!'] ?? 0; row.worst.push(+m[6]); row.p99.push(+m[5]); row.median.push(+m[4]);
  }
}
const mid = (a) => a.sort((x, y) => x - y)[Math.floor(a.length / 2)];
for (const [mode, kinds] of Object.entries(table)) for (const [kind, builds] of Object.entries(kinds)) console.log(mode.padEnd(7), kind.padEnd(16), ['will', 'plain'].map((b) => { const r = builds[b]; return r ? `${b}: frames ${r.frames} late ${r.late} dropped ${r.dropped} worst ${Math.max(...r.worst)} (middle ${mid(r.worst)}) 99% ${mid(r.p99)} median ${mid(r.median)}` : ''; }).join('  |  '));
