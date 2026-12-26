// what is asked for on the first change to another game, and what each answer sets off (dist-names)
import { launch } from './lib.mjs';
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] }), c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.addInitScript(() => { window.__wishtoryCalls = []; });
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
for (const g of ['Honkai: Star Rail', 'Zenless Zone Zero', 'Genshin Impact']) {
  await page.evaluate(() => { window.__wishtoryCalls.length = 0; window.__log = []; const t = performance.now(); new MutationObserver((all) => window.__log.push(`${(performance.now() - t).toFixed(0)}: ${all.length}`)).observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true }); });
  await page.getByRole('button', { name: g, exact: true }).first().click(); await page.waitForTimeout(1200);
  console.log(g, await page.evaluate(() => [window.__wishtoryCalls.map((x) => x.cmd + ' ' + JSON.stringify(x.args)).join(', '), 'changes of the document at', window.__log.slice(0, 14).join('  ')]));
}
await b.close();
