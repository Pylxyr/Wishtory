import { launch } from './lib.mjs'; import { writeFileSync } from 'node:fs';
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
const c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(6000);
await b.startTracing(page, { categories: ['cc', 'benchmark', 'gpu', 'viz', 'blink', 'devtools.timeline', 'disabled-by-default-devtools.timeline', 'disabled-by-default-devtools.timeline.frame', 'toplevel', 'disabled-by-default-v8.cpu_profiler'] });
await page.waitForTimeout(300); await page.locator('#page [role=tab]').nth(1).click(); await page.waitForTimeout(1300);
writeFileSync('e2e/out/trace-pool.json', await b.stopTracing()); await b.close();
