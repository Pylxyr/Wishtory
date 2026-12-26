import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [[`    const from = Math.min(...[...dial.querySelectorAll('path')].flatMap((path) => [0, 0.25, 0.5, 0.75].map((at) => {
      const p = path.getPointAtLength(at * path.getTotalLength());
      return Math.hypot(p.x, p.y) * width / 200;
    })));`, `    const corners = [...dial.querySelectorAll('path')].flatMap((path) => [...path.getAttribute('d').matchAll(/[ML](\\S+) (-?[\\d.]+)/g)]);
    const from = Math.min(...corners.map(([, right, down]) => Math.hypot(right, down) * width / 200));`]]);
