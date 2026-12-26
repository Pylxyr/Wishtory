import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/Dial.svelte', [["of {rates.length}<span class=\"unit\"> pulls</span></span>", "of {rates.length}<span class=\"unit\">{' '}pulls</span></span>"]]);
edit('e2e/overview.mjs', [
["/** What is no overflow but not right either: art without room to be seen, in rem, and a strip that needs a second row on a screen. */",
 "/** What is no overflow but not right either: art without room to be seen, in rem, a dial whose words reach into its ticks, and a\n * strip that needs a second row on a screen. */"],
["  const rows = new Set(", `  for (const dial of document.querySelectorAll('.dial.\${game}, .dial[role=img]')) {
    const { left, top, width, height } = dial.getBoundingClientRect(), x = left + width / 2, y = top + height / 2;
    const from = Math.min(...[...dial.querySelectorAll('path')].flatMap((path) => [0, 0.25, 0.5, 0.75].map((at) => {
      const p = path.getPointAtLength(at * path.getTotalLength());
      return Math.hypot(p.x, p.y) * width / 200;
    })));
    for (const word of dial.querySelectorAll('.middle > *')) {
      const box = word.getBoundingClientRect(), far = Math.max(...[box.left, box.right].map((side) => Math.hypot(side - x, (box.top + box.bottom) / 2 - y)));
      if (far > from - 1) wrong.push(\`"\${word.innerText}" reaches \${(far - from).toFixed(1)} px into the ticks of its dial\`);
    }
  }
  const rows = new Set(`]]);
let c = readFileSync('e2e/overview.mjs', 'utf8').replace("'.dial.${game}, .dial[role=img]'", "'#page .dial[role=img]'"); writeFileSync('e2e/overview.mjs', c);
