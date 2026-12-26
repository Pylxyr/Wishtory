import { readFileSync, writeFileSync } from 'node:fs';
let c = readFileSync('e2e/overview.mjs', 'utf8');
const a = c.indexOf('/** Notes in every frame how many ticks of the chosen dial are lit'), b = c.indexOf("check('a key changes the pictures at once as well'");
if (a < 0 || b < a) throw new Error('moved');
c = c.slice(0, a) + `/** Notes which numbers the chosen dial shows, one after the other, with the first and the last frame of each. */
const noteDial = () => {
  window.dial = [];
  const look = (now) => {
    const lit = [...document.querySelectorAll('#pool-stage .dial[role=img] path.lit')].map((path) => path.getAttribute('d')?.match(/M/g)?.length ?? 0);
    const sum = lit.reduce((all, one) => all + one, 0), last = window.dial.at(-1);
    if (last?.lit === sum) last.until = now; else if (lit.length) window.dial.push({ lit: sum, from: now, until: now });
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
};
check('the dial takes its time for what is new, is quick for another pool, and does what a key says at once', { width: 1360 }, async (page) => {
  /** How long the dial ran until it showed \`to\`, in ms, and over how many numbers. */
  const ran = async (act, to) => {
    await act();
    await page.waitForFunction((to) => window.dial.length > 1 && window.dial.at(-1).lit === to && window.dial.at(-1).until - window.dial.at(-1).from > 100, to);
    return page.evaluate(() => {
      const all = window.dial;
      window.dial = all.slice(-1); // the next run begins there
      return { ms: Math.round(all.at(-1).from - all[0].until), numbers: all.length - 1 };
    });
  };
  const slowly = async (what, act, to) => { const { ms } = await ran(act, to); assert.ok(ms > 420 && ms < 1000, \`\${what}: \${ms} ms\`); };
  const quickly = async (what, act, to) => { const { ms, numbers } = await ran(act, to); assert.ok(ms > 100 && ms < 400 && numbers > 4, \`\${what}: \${ms} ms, \${numbers} numbers\`); };
  const atOnce = async (what, act, to) => { const { numbers } = await ran(act, to); assert.equal(numbers, 1, what); };
  const game = (name) => () => page.getByRole('button', { name }).click(), press = (key) => () => page.keyboard.press(key), choose = (name) => () => pool(page, name).click();

  await page.addInitScript(noteDial);
  await slowly('when the app opens', () => page.reload(), 61);
  await quickly('another pool', choose('Weapon'), 33);
  await atOnce('another pool, by a key', press('ArrowRight'), 45);
  await atOnce('another game, by a key', press('Control+2'), 78);
  await slowly('a game that was not open yet', game('Zenless Zone Zero'), 12);
  await quickly('a game that was', game('Genshin Impact'), 45);
  await quickly('back to the first pool', choose('Character'), 61);
  // Pulls that were added are news, also when somebody types while they arrive.
  const now = await page.evaluate(() => document.querySelector('#pool-stage .count').innerText);
  assert.equal(now, '61');
  await page.getByRole('button', { name: 'Refresh', exact: true }).click();
  await page.waitForFunction(() => document.querySelector('#pool-stage .count').innerText !== '61');
  await page.keyboard.press('Shift');
  const added = Number(await page.evaluate(() => document.querySelector('#pool-stage .count').innerText));
  await slowly('pulls that were added', () => {}, added);
});

` + c.slice(b);
writeFileSync('e2e/overview.mjs', c);
