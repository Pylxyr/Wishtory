import { launch } from './lib.mjs'; import { writeFileSync } from 'node:fs';
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
const page = await (await b.newContext({ viewport: null })).newPage();
await page.goto('http://127.0.0.1:1483/'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
const say = async (name, act) => {
  await b.startTracing(page, { categories: ['gpu', 'gpu.dawn', 'disabled-by-default-gpu.dawn', 'skia', 'skia.gpu', 'skia.shaders', 'disabled-by-default-skia', 'disabled-by-default-skia.gpu', 'disabled-by-default-skia.gpu.cache', 'disabled-by-default-skia.shaders', 'toplevel'] });
  await act(); await page.waitForTimeout(1600); const buf = await b.stopTracing(); writeFileSync(`e2e/out/trace-label-${name}.json`, buf);
  const t = JSON.parse(buf).traceEvents, by = {}; for (const e of t) if (/ipeline|HLSL|D3D|Compile/.test(e.name) && (e.dur ?? 0) > 3000 || /label/.test(JSON.stringify(e.args ?? {}))) { const k = `${e.name} ${JSON.stringify(e.args).slice(0, 260)}`; by[k] = Math.max(by[k] ?? 0, (e.dur ?? 0) / 1000); }
  console.log(`== ${name}`); for (const [k, v] of Object.entries(by).sort((x, y) => y[1] - x[1]).slice(0, 14)) console.log(v.toFixed(1), k);
};
await say('sr', () => page.keyboard.press('Control+2')); await say('weapon', () => page.locator('#page [role=tab]').nth(1).click()); await say('zzz', () => page.keyboard.press('Control+3'));
await b.close();
