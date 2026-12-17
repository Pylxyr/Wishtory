// The review matrix: every game's Overview and History at every common window size, dark and light, with animations off,
// plus a blurred "squint" shot per game. Saves to e2e/out/matrix/ and prints a layout report per shot.
// Sizes are CSS pixels (a 4K screen at 150 % scaling is 2560x1440; 3840x2160 here is the 100 % worst case).
// Usage: node e2e/matrix.mjs
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { openBrowser, sleep, startApp } from './harness.mjs';

const out = fileURLToPath(new URL('./out/matrix/', import.meta.url));
await mkdir(out, { recursive: true });
const GAMES = [['genshin', 'Genshin'], ['star_rail', 'Star Rail'], ['zenless', 'Zenless Zone Zero']];
const SIZES = [
  [1024, 700, 'small laptop'], [1280, 720, '720p'], [1360, 900, 'default'], [1920, 1080, '1080p'],
  [2560, 1440, '1440p'], [3840, 2160, '2160p'],
  [2560, 1080, 'ultrawide 21:9'], [3440, 1440, 'ultrawide 21:9 1440'], [5120, 1440, 'super ultrawide 32:9'],
  [1080, 1920, 'portrait 1080p'], [1440, 2560, 'portrait 1440p'], [2160, 3840, 'portrait 2160p'], [900, 1440, 'portrait 16:10']
];
const app = await startApp();
const errors = [];
const report = [];

// What the screenshot cannot say: sideways scroll, anything poking out of its column, text that does not fit its box.
const layout = () => {
  const bad = [];
  const root = document.documentElement;
  if (root.scrollWidth > innerWidth + 1) bad.push(`page scrolls sideways (${root.scrollWidth} > ${innerWidth})`);
  const page = document.querySelector('.page')?.getBoundingClientRect();
  if (page) {
    for (const [i, c] of [...document.querySelectorAll('.pool')].entries()) {
      const r = c.getBoundingClientRect();
      if (r.left < page.left - 0.5 || r.right > page.right + 0.5) bad.push(`card ${i + 1} outside the column`);
    }
    const bar = document.querySelector('.pagebar')?.getBoundingClientRect();
    if (bar && Math.abs(bar.left + 28 - page.left) > 40 && bar.width > 1300) bad.push(`title bar and page column are ${Math.round(Math.abs(bar.left + 28 - page.left))}px apart`);
  }
  for (const el of document.querySelectorAll('.pool .ttl, .pool .gtext span, .pool .when, .table td, .btn')) {
    if (el.closest('.scroll') && el.matches('td')) { if (el.scrollWidth > el.clientWidth + 1 && el.matches('td:last-child')) bad.push(`time cell clipped: ${el.textContent.trim().slice(0, 24)}`); continue; }
    if (!el.matches('.ttl') && el.scrollWidth > el.clientWidth + 1 && getComputedStyle(el).overflow === 'visible') bad.push(`text overflows: ${el.textContent.trim().slice(0, 30)}`);
  }
  const gaps = [...document.querySelectorAll('.pools')].map((g) => {
    const cs = [...g.querySelectorAll('.poolwrap')].map((c) => c.getBoundingClientRect());
    return cs.length > 1 ? Math.round(cs[1].left - cs[0].right) : null;
  }).filter((g) => g !== null && g > 0);
  return { bad, columns: [...document.querySelectorAll('.pools')].map((g) => getComputedStyle(g).gridTemplateColumns.split(' ').length), gaps, pageWidth: page ? Math.round(page.width) : 0 };
};

try {
  for (const [width, height, name] of SIZES) {
    const b = await openBrowser({ width, height });
    b.errors.forEach((e) => errors.push(e));
    await b.page.goto(app.url); await b.page.waitForSelector('.shell'); await sleep(1500);
    await b.page.evaluate(() => document.documentElement.setAttribute('data-motion', 'off'));
    for (const scheme of ['dark', 'light']) {
      await b.page.emulateMedia({ colorScheme: scheme });
      for (const [id, label] of GAMES) {
        const tag = `${id}-${width}x${height}-${scheme}`;
        await b.page.getByRole('button', { name: new RegExp(label) }).first().click();
        await b.page.getByRole('tab', { name: 'Overview' }).click(); await sleep(900);
        await b.page.screenshot({ path: `${out}${tag}-overview.png` });
        report.push([`${tag} overview`, name, await b.page.evaluate(layout)]);
        await b.page.getByRole('tab', { name: 'History' }).click(); await sleep(800);
        await b.page.screenshot({ path: `${out}${tag}-history.png` });
        report.push([`${tag} history`, name, await b.page.evaluate(layout)]);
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
let problems = 0;
for (const [tag, name, r] of report) {
  const line = `${r.bad.length ? 'FAIL' : 'ok  '} ${tag.padEnd(40)} ${name.padEnd(22)} cols ${r.columns.join('/') || '-'} gap ${r.gaps.join('/') || '-'} column ${r.pageWidth}px`;
  if (r.bad.length) problems += r.bad.length;
  console.log(line + (r.bad.length ? '\n      ' + [...new Set(r.bad)].join('\n      ') : ''));
}
console.log(errors.length ? 'Errors:\n' + errors.join('\n') : 'No page errors.');
console.log(problems ? `${problems} layout problem(s)` : `All ${report.length} layouts are clean`);
process.exit(problems || errors.length ? 1 : 0);
