import { openBrowser } from '../harness.mjs';
const { browser, page } = await openBrowser({ width: 2560, height: 1080, pictures: true });
await page.goto('http://127.0.0.1:1483/'); await page.locator('#page h2').first().waitFor(); await page.waitForTimeout(800);
const beside = page.getByRole('region', { name: 'Weapon Event Wish' });
const { x, y, width, height } = await beside.boundingBox(); console.log(x, y, width, height);
console.log(await page.evaluate(([x, y]) => document.elementsFromPoint(x, y).slice(0, 8).map((e) => `${e.tagName}.${e.className} ${getComputedStyle(e).position} ${getComputedStyle(e).zIndex}`), [x + width / 2, y + height * 0.4]));
console.log(await page.evaluate(() => { const b = [...document.querySelectorAll('#page h2 button')][0], a = getComputedStyle(b, '::after'); return [getComputedStyle(b).position, a.position, a.width, a.height, a.zIndex, a.content]; }));
await browser.close();
