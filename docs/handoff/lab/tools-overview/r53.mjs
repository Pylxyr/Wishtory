import { readFileSync, writeFileSync } from 'node:fs';
let c = readFileSync('e2e/overview.mjs', 'utf8');
const old = c.indexOf('  // In the frame in which the next pictures are there, nobody'), end = c.indexOf("  assert.deepEqual({ moving, pictures }, { moving: 0, pictures: 2 });\n", old);
if (old < 0 || end < 0) throw new Error('moved');
c = c.slice(0, old) + `  assert.deepEqual(await firstFrame(page, 'weapon', 'click'), { moving: [], pictures: 2 });
` + c.slice(end + "  assert.deepEqual({ moving, pictures }, { moving: 0, pictures: 2 });\n".length);
const at = "check('without animations everything is there at once'";
if (!c.includes(at)) throw new Error('at');
c = c.replace(at, () => `/** Changes to a pool of two things, and tells what is on its way and how many pictures there are in the frame in which both have come. */
const firstFrame = (page, to, how) => page.evaluate(([to, how]) => new Promise((done) => {
  const tab = document.getElementById(\`pool-stage-tab-\${to}\`);
  if (how === 'click') tab.click();
  else { tab.previousElementSibling.focus(); tab.previousElementSibling.dispatchEvent(new KeyboardEvent('keydown', { key: how, bubbles: true, cancelable: true })); }
  const look = () => {
    if (document.querySelectorAll('#pool-stage .picture.visible.thing').length < 2) { requestAnimationFrame(look); return; }
    requestAnimationFrame(() => done({
      moving: document.getAnimations().filter((one) => one.playState === 'running').map((one) => one.effect.target).filter((what) => how === 'click' || what.closest('#pool-stage')).map((what) => what.className),
      pictures: document.querySelectorAll('#pool-stage .picture').length
    }));
  };
  look();
}), [to, how]);

/** Notes in every frame how many ticks of the chosen dial are lit, when that has changed. */
const noteDial = () => {
  window.dial = [];
  const look = () => {
    const paths = [...document.querySelectorAll('#pool-stage .dial[role=img] path.lit')];
    const lit = paths.reduce((sum, path) => sum + (path.getAttribute('d')?.match(/M/g)?.length ?? 0), 0);
    if (paths.length && window.dial.at(-1)?.lit !== lit) window.dial.push({ lit, at: performance.now() });
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
};
check('the dial takes its time for what is new, is quick for another pool, and does what a key says at once', { width: 1360 }, async (page) => {
  /** From the first change to the last: how long it took, in ms, and over how many numbers it went. */
  const ran = async (act, to) => {
    await page.evaluate(() => { window.dial.length = Math.min(window.dial.length, 0); });
    await act();
    await page.waitForFunction((to) => window.dial.at(-1)?.lit === to, to);
    await sleep(100);
    const all = await page.evaluate(() => window.dial);
    assert.equal(all.at(-1).lit, to);
    return { ms: Math.round(all.at(-1).at - all[0].at), steps: all.length };
  };
  const slow = ({ ms }, what) => assert.ok(ms > 420 && ms < 1000, \`\${what}: \${ms} ms\`), quick = ({ ms, steps }, what) => assert.ok(ms > 100 && ms < 400 && steps > 4, \`\${what}: \${ms} ms, \${steps} numbers\`);
  const atOnce = ({ steps }, what) => assert.ok(steps === 1, \`\${what}: \${steps} numbers\`);
  const game = (name) => page.getByRole('button', { name }).click();
  await page.addInitScript(noteDial);
  await page.reload();
  await page.waitForFunction(() => window.dial.at(-1)?.lit === 61);
  slow(await page.evaluate(() => ({ ms: window.dial.at(-1).at - window.dial[0].at })), 'when the app opens');
  // Emptied while nothing changes, the first entry is the number the dial goes on from; that is a step of its own.
  const from = async (act, to) => { const run = await ran(act, to); return { ...run, steps: run.steps }; };
  quick(await from(() => pool(page, 'Weapon').click(), 33), 'another pool');
  atOnce(await from(() => page.keyboard.press('ArrowRight'), 45), 'another pool, by a key');
  atOnce(await from(() => page.keyboard.press('Control+2'), 78), 'another game, by a key');
  await sleep(1100); // what comes a second after a key is no answer to it any more
  slow(await from(() => game('Zenless Zone Zero'), 12), 'a game that was not open yet');
  quick(await from(() => game('Genshin Impact'), 45), 'a game that was');
  await ran(() => pool(page, 'Character').click(), 61);
  await openAccount(page, 'Aether');
  await sleep(500);
  await page.evaluate(() => { window.dial.length = 0; });
  await openAccount(page, 'Lumine');
  await page.waitForFunction(() => window.dial.at(-1)?.lit === 61);
  quick(await page.evaluate(() => ({ ms: window.dial.at(-1).at - window.dial[0].at, steps: window.dial.length })), 'another account');
});

check('a key changes the pictures at once as well', { width: 1360, pictures: true }, async (page) => {
  await settled(page);
  assert.deepEqual(await firstFrame(page, 'weapon', 'ArrowRight'), { moving: [], pictures: 2 });
});

` + at);
writeFileSync('e2e/overview.mjs', c);
