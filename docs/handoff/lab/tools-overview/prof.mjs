// node prof.mjs [changes] [pools|games]   where the script of a change goes, by function, in ms per change (dist-names has readable names)
import { launch } from './lib.mjs';
const [times = '80', what = 'pools', size = '1920x1080'] = process.argv.slice(2);
const b = await launch({ headless: false, args: [`--window-size=${size.replace('x', ',')}`, '--window-position=0,0'] }), c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
const go = (i) => what === 'pools' ? page.evaluate((i) => document.getElementById('pool-stage-tab-' + ['weapon', 'standard', 'chronicled', 'character'][i % 4]).click(), i) : page.evaluate((i) => { const n = ['Honkai: Star Rail', 'Zenless Zone Zero', 'Genshin Impact'][i % 3]; [...document.querySelectorAll('button')].find((e) => (e.ariaLabel ?? e.textContent).trim() === n || e.title === n).click(); }, i);
const gap = what === 'pools' ? 260 : 700; for (let i = 0; i < 12; i++) { await go(i); await page.waitForTimeout(gap); }
const cdp = await c.newCDPSession(page); await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 60 }); await cdp.send('Profiler.start');
for (let i = 0; i < +times; i++) { await go(i); await page.waitForTimeout(gap); }
const { profile } = await cdp.send('Profiler.stop'); await b.close();
const nodes = new Map(profile.nodes.map((n) => [n.id, { ...n, self: 0 }])), parent = new Map(); for (const n of profile.nodes) for (const k of n.children ?? []) parent.set(k, n.id);
profile.samples.forEach((id, i) => { nodes.get(id).self += profile.timeDeltas[i] / 1000; });
const name = (n) => `${n.callFrame.functionName || '(nameless)'} ${n.callFrame.url.split('/').at(-1).split('?')[0].slice(0, 26)}:${n.callFrame.lineNumber + 1}`, self = {}, total = {};
for (const n of nodes.values()) { if (!n.self) continue; self[name(n)] = (self[name(n)] ?? 0) + n.self; const seen = new Set(); for (let id = n.id; id !== undefined; id = parent.get(id)) { const k = name(nodes.get(id)); if (!seen.has(k)) { seen.add(k); total[k] = (total[k] ?? 0) + n.self; } } }
const top = (o, n) => Object.entries(o).filter(([k]) => !/^\((idle|root)/.test(k)).sort((x, y) => y[1] - x[1]).slice(0, n).map(([k, v]) => `${(v / +times).toFixed(3).padStart(7)}  ${k}`).join('\n');
console.log('self, ms per change\n' + top(self, 28) + '\n\nwith all it calls\n' + top(total, 45));
