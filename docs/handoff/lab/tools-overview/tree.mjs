// node tree.mjs [rounds] [min ms]   what the script does between the click and the frame, as a tree, in ms per change (dist-names)
import { launch } from './lib.mjs';
const [rounds = '6', min = '0.12'] = process.argv.slice(2), b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] }), c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
const pools = (process.env.POOLS ?? 'weapon,standard,chronicled,character').split(','), go = (p) => page.evaluate((id) => { performance.mark('change'); document.getElementById(id).click(); }, 'pool-stage-tab-' + p);
for (const p of [...pools, ...pools]) { await go(p); await page.waitForTimeout(700); }
const root = { name: 'all', ms: 0, kids: new Map() }; let n = 0;
for (let r = 0; r < +rounds; r++) for (const p of pools) {
  await b.startTracing(page, { categories: ['blink.user_timing', 'devtools.timeline', 'toplevel', 'disabled-by-default-v8.cpu_profiler', 'disabled-by-default-v8.cpu_profiler.hires'] }); await go(p); await page.waitForTimeout(500);
  const { traceEvents: ev } = JSON.parse((await b.stopTracing()).toString()), mark = ev.find((e) => e.name === 'change'); const chunks = ev.filter((e) => e.name === 'ProfileChunk' && e.pid === mark.pid), head = ev.filter((e) => e.name === 'Profile' && e.pid === mark.pid);
  for (const h of head) { const nodes = new Map(); let t = h.args.data.startTime; const mine = chunks.filter((x) => x.id === h.id).sort((x, y) => x.ts - y.ts); if (h.tid !== mark.tid && !mine.length) continue;
    for (const ch of mine) { const { cpuProfile = {}, timeDeltas = [] } = ch.args.data; for (const x of cpuProfile.nodes ?? []) nodes.set(x.id, x); (cpuProfile.samples ?? []).forEach((id, i) => { t += timeDeltas[i]; if (t < mark.ts || t > mark.ts + 9000) return; const path = []; for (let k = id; k !== undefined; k = nodes.get(k)?.parent) { const f = nodes.get(k)?.callFrame; if (f) path.unshift(`${f.functionName || 'fn'}:${(f.lineNumber ?? 0) + 1}`); } let at = root; at.ms += timeDeltas[i] / 1000; for (const name of path) { let kid = at.kids.get(name); if (!kid) at.kids.set(name, kid = { name, ms: 0, kids: new Map() }); kid.ms += timeDeltas[i] / 1000; at = kid; } }); } }
  n++; await page.waitForTimeout(300);
}
await b.close();
const show = (node, depth) => { for (const k of [...node.kids.values()].sort((x, y) => y.ms - x.ms)) { if (k.ms / n < +min) break; let one = k, names = [k.name]; while (one.kids.size === 1 && [...one.kids.values()][0].ms > one.ms * 0.97) { one = [...one.kids.values()][0]; names.push(one.name); } console.log(`${(k.ms / n).toFixed(2).padStart(6)} ${'  '.repeat(depth)}${names.length > 3 ? names[0] + ' > … > ' + names.at(-1) : names.join(' > ')}`); show(one, depth + 1); } };
show(root, 0);
