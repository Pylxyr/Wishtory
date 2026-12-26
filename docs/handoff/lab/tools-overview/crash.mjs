// node crash.mjs <on|off motion> <changes> [flags…]   does the page live through so many changes of game?
import { launch } from './lib.mjs';
const [motion = 'on', times = '9', ...flags] = process.argv.slice(2);
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0', ...flags] }), c = await b.newContext({ viewport: null, reducedMotion: motion === 'off' ? 'reduce' : 'no-preference' }), page = await c.newPage();
let dead = false; page.on('crash', () => { dead = true; });
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
const traced = process.env.TRACED === '1', pools = +(process.env.POOLS ?? 0);
for (let i = 0; i < pools; i++) { await page.locator('#page [role=tab]').nth([1, 2, 3, 0][i % 4]).click(); await new Promise((r) => setTimeout(r, 700)); }
let n = 0; for (; n < +times && !dead; n++) { if (traced) await b.startTracing(page, { categories: ['cc', 'benchmark', 'disabled-by-default-devtools.timeline.frame'] }).catch(() => {}); await Promise.race([page.keyboard.press(`Control+${[2, 3, 1][n % 3]}`), new Promise((r) => setTimeout(r, 3000))]).catch(() => {}); await new Promise((r) => setTimeout(r, 1200)); const lives = await Promise.race([page.evaluate(() => 1).catch(() => 0), new Promise((r) => setTimeout(r, 4000, 0))]); if (!lives) { dead = true; } if (traced) await Promise.race([b.stopTracing().catch(() => {}), new Promise((r) => setTimeout(r, 5000))]); }
console.log(`traced ${traced}, ${pools} pools first,`, motion, flags.join(' ') || 'no flags', dead ? `DEAD after ${n} changes` : `lives after ${n} changes`); await b.close().catch(() => {});
