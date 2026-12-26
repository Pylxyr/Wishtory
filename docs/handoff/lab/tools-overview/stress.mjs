// node stress.mjs <WxH> <changes> [ms between]   many changes of pool in one page: does it live, and does what it holds stay level?
import { launch, open, settle } from './lib.mjs';
const [size = '3840x1080', times = '120', pause = '150'] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch(), { page } = await open(b, { width, height }); let dead = ''; page.on('crash', () => { dead = 'CRASHED'; });
await settle(page, 2500); const cdp = await page.context().newCDPSession(page); await cdp.send('Performance.enable');
const say = async (n) => { await cdp.send('HeapProfiler.collectGarbage'); const { nodes, documents } = await cdp.send('Memory.getDOMCounters'), m = Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map((x) => [x.name, x.value])); const ghosts = await page.evaluate(() => [document.querySelectorAll('[data-leaves]').length, document.querySelectorAll('.stages .picture').length]); console.log(`${size} after ${String(n).padStart(4)}: heap ${(m.JSHeapUsedSize / 1e6).toFixed(1)} MB, nodes ${nodes}, documents ${documents}, leaving ${ghosts[0]}, pictures ${ghosts[1]}`); };
try { await say(0); const ids = await page.evaluate(() => [...document.querySelectorAll('.strip [role=tab]')].map((e) => e.id));
  for (let i = 1; i <= +times; i++) { await page.evaluate((id) => document.getElementById(id).click(), ids[(i * 3 + Math.floor(i / 4)) % ids.length]); await page.waitForTimeout(+pause); if (i % 40 === 0) { await page.waitForTimeout(600); await say(i); } }
  console.log('lives'); } catch (e) { console.log(dead || 'failed', String(e).split('\n')[0]); }
await b.close().catch(() => {});
