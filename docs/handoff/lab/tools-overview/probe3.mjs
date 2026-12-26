import { openBrowser } from '../harness.mjs';
const { browser, page } = await openBrowser({ width: 640, height: 480, pictures: true, still: true, store: { 'wishtory.game': 'star_rail' } });
await page.goto('http://127.0.0.1:1483/'); await page.locator('#page h2').first().waitFor(); await page.waitForTimeout(1000);
await page.evaluate(() => { window.__o = []; const look = () => { const area = document.querySelector('#page'); if (area.scrollWidth > area.clientWidth) { const right = area.getBoundingClientRect().right; window.__o.push([[...area.querySelectorAll("#pool-stage .picture")].slice(-2).map((p) => p.className + " IMG " + p.firstElementChild.getAttribute("style") + " h=" + getComputedStyle(p.firstElementChild).height + " complete=" + p.firstElementChild.complete + " cont=" + p.parentElement.clientWidth + "x" + p.parentElement.clientHeight).join(" ;; "), Math.round(performance.now()), area.scrollWidth, ...[...area.querySelectorAll('*')].filter((e) => e.getBoundingClientRect().right > right + 1).map((e) => `${e.tagName}.${e.className} ${e.getBoundingClientRect().left | 0}..${e.getBoundingClientRect().right | 0}`)].join(' | ')); } requestAnimationFrame(look); }; look(); });
await page.getByRole('tab', { name: / Light Cone / }).click(); await page.waitForTimeout(1200);
console.log(await page.evaluate(() => window.__o));
await browser.close();
