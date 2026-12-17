// The review matrix: every game's Overview at 1024x700, 1360x900 and 1920x1080, dark and light, with animations off, plus
// History at 1024x700 and a blurred "squint" shot per game. Saves to e2e/out/matrix/. Usage: node e2e/matrix.mjs
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { openBrowser, sleep, startApp } from './harness.mjs';

const out = fileURLToPath(new URL('./out/matrix/', import.meta.url));
await mkdir(out, { recursive: true });
const GAMES = [['genshin', 'Genshin'], ['star_rail', 'Star Rail'], ['zenless', 'Zenless Zone Zero']];
const app = await startApp();
let errors = [];
try {
  for (const [width, height] of [[1024, 700], [1360, 900], [1920, 1080]]) {
    const b = await openBrowser({ width, height });
    errors = errors.concat(b.errors);
    await b.page.goto(app.url); await b.page.waitForSelector('.shell'); await sleep(1500);
    await b.page.evaluate(() => document.documentElement.setAttribute('data-motion', 'off'));
    for (const scheme of ['dark', 'light']) {
      await b.page.emulateMedia({ colorScheme: scheme });
      for (const [id, label] of GAMES) {
        await b.page.getByRole('button', { name: new RegExp(label) }).first().click();
        await b.page.getByRole('tab', { name: 'Overview' }).click(); await sleep(900);
        await b.page.screenshot({ path: `${out}${id}-overview-${width}-${scheme}.png` });
        if (width === 1024) {
          await b.page.getByRole('tab', { name: 'History' }).click(); await sleep(800);
          await b.page.screenshot({ path: `${out}${id}-history-${width}-${scheme}.png` });
        }
        if (width === 1360 && scheme === 'dark') {
          await b.page.getByRole('tab', { name: 'Overview' }).click(); await sleep(500);
          await b.page.addStyleTag({ content: '.squint{filter:blur(6px)}' });
          await b.page.evaluate(() => document.querySelector('.main').classList.add('squint'));
          await b.page.screenshot({ path: `${out}${id}-squint.png` });
          await b.page.evaluate(() => document.querySelector('.main').classList.remove('squint'));
        }
      }
    }
    await b.browser.close();
  }
} finally {
  app.stop();
}
console.log(errors.length ? 'Errors:\n' + errors.join('\n') : 'No page errors.');
