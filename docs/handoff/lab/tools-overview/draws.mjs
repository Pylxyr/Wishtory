// node draws.mjs <name> <motion on|off> <pools> <games> [flags…]   does the page still draw after each change of game?
import { launch } from './lib.mjs';
const [name, motion, pools, games, ...flags] = process.argv.slice(2);
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0', ...flags] }), c = await b.newContext({ viewport: null, reducedMotion: motion === 'off' ? 'reduce' : 'no-preference' }), page = await c.newPage();
const said = []; page.on('console', (m) => { if (['error', 'warning'].includes(m.type())) said.push(m.text().slice(0, 160)); }); page.on('crash', () => said.push('CRASH'));
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
const draws = () => Promise.race([page.evaluate(() => new Promise((done) => { const from = performance.now(); let n = 0; const f = () => { if (++n === 5) done(Math.round(performance.now() - from)); else requestAnimationFrame(f); }; requestAnimationFrame(f); setTimeout(() => done(`only ${n} frames in 1.5 s`), 1500); })), new Promise((r) => setTimeout(r, 4000, 'no answer'))]).catch((e) => String(e).split('\n')[0]);
for (let i = 0; i < +pools; i++) { await page.locator('#page [role=tab]').nth([1, 2, 3, 0][i % 4]).click(); await page.waitForTimeout(700); }
let bad = 0, first = ''; for (let i = 0; i < +games; i++) { await page.keyboard.press(`Control+${[2, 3, 1][i % 3]}`); await new Promise((r) => setTimeout(r, 900)); const d = await draws(); if (typeof d === 'string') { bad++; first ||= `change ${i + 1}: ${d}`; if (bad > 2) break; } }
console.log(name.padEnd(30), bad ? `STOPS DRAWING, ${first}` : `draws after each of ${games} changes`, said.join(' / ').slice(0, 300)); await b.close().catch(() => {});
