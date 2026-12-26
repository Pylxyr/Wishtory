import { readFileSync, writeFileSync } from 'node:fs';
let c = readFileSync('e2e/overview.mjs', 'utf8');
const a = "check('nobody stands under the name of somebody else for long'";
if (!c.includes(a)) throw new Error('at');
c = c.replace(a, () => `/** Every picture that can be seen on the page: whose, where it stands, and how much of it is there. */
const standing = () => [...document.querySelectorAll('#page .picture')].flatMap((picture) => {
  let strength = 1;
  for (let e = picture; e?.id !== 'page'; e = e.parentElement) { const { opacity, visibility, display } = getComputedStyle(e); strength *= display === 'none' || visibility === 'hidden' ? 0 : Number(opacity); }
  const img = picture.querySelector('img'), { x, y, width } = img.getBoundingClientRect();
  return strength > 0.02 ? [{ who: img.src.split('/').at(-1), x: Math.round(x), y: Math.round(y), width: Math.round(width), strength }] : [];
});
for (const [game, size, from, to] of [['genshin', [1440, 900], 'character', 'standard'], ['genshin', [2560, 1080], 'character', 'weapon'], ['star_rail', [1080, 1920], 'character', 'weapon']]) {
  check(\`nobody moves to leave: a picture melts where it stood, \${game} in \${size.join(' by ')}\`, { ...at(game), width: size[0], height: size[1], pictures: true }, async (page) => {
    await settled(page);
    const go = (name) => page.evaluate((one) => document.getElementById(\`pool-stage-tab-\${one}\`).click(), name);
    for (const name of [to, from]) { await go(name); await sleep(400); await settled(page); }
    await page.evaluate(\`window.__standing = \${standing}\`);
    const same = (a, b) => a.who === b.who && ['x', 'y', 'width'].every((side) => Math.abs(a[side] - b[side]) <= 2);
    for (const name of [to, from]) {
      const before = await page.evaluate(() => window.__standing());
      await page.evaluate(() => { window.__frames = []; const look = () => { if (!window.__frames) return; window.__frames.push(window.__standing()); requestAnimationFrame(look); }; requestAnimationFrame(look); });
      await go(name);
      await sleep(600);
      const frames = await page.evaluate(() => { const all = window.__frames; window.__frames = null; return all; });
      await settled(page);
      const after = await page.evaluate(() => window.__standing());
      const strays = frames.flat().filter((one) => ![...before, ...after].some((other) => same(one, other)));
      assert.deepEqual([...new Set(strays.map(({ who: whose, x, y }) => \`\${whose} at \${x}, \${y}\`))], [], \`on the way to \${name}\`);
      const changes = [...before.filter((one) => !after.some((other) => same(one, other))), ...after.filter((one) => !before.some((other) => same(one, other)))];
      assert.ok(changes.length > 1, 'somebody goes and somebody comes');
      const cut = changes.filter((one) => !frames.flat().some((other) => same(one, other) && other.strength > 0.05 && other.strength < 0.95));
      assert.deepEqual(cut.map(({ who: whose }) => whose), [], \`each of them fades on the way to \${name}\`);
    }
  });
}

` + a);
writeFileSync('e2e/overview.mjs', c);
