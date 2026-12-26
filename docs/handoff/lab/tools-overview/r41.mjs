import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
let c = readFileSync('e2e/overview.mjs', 'utf8');
const a = c.indexOf("check('a change of game has little to build, and sets the names of its people once'"), b = c.indexOf("check('nothing of the page is drawn with a gradient");
c = c.slice(0, a) + `/** Goes to the game with this key and waits until its page has its numbers and the last one is gone. */
const enter = async (page, key) => {
  await page.keyboard.press(\`Control+\${key}\`);
  await becomes(() => page.evaluate(() => document.documentElement.dataset.move ?? null), null);
  await ready(page);
};
for (const [pictures, how] of [[true, ''], [false, ', also where emblems stand for the pictures']]) {
  check(\`a change of game has little to build\${how}\`, { width: 2560, height: 1080, pictures }, async (page) => {
    for (const key of [2, 3, 1]) {
      await enter(page, key);
      if (!pictures) await becomes(async () => (await seen(page)).every((one) => /^\\p{L}$/u.test(one)), true);
      const all = await page.locator('#page *').count();
      assert.ok(all < 300, \`\${GAMES[key - 1]} has \${all} elements\`);
    }
  });
}

check('a game that was open before sets the names of its people once', { width: 1366, height: 768, pictures: true }, async (page) => {
  await enter(page, 2);
  const size = () => stage(page).locator('.figures').evaluate((e) => e.style.getPropertyValue('--name-size'));
  await becomes(size, 'var(--size-body)'); // four beside each other: no name has the size it would like to have
  await enter(page, 1);
  await page.evaluate(() => {
    window.__set = [];
    new MutationObserver((all) => window.__set.push(...all.filter(({ target }) => target.matches('.figures')).map(({ target }) => target.style.getPropertyValue('--name-size'))))
      .observe(document.body, { subtree: true, attributes: true, attributeFilter: ['style'] });
  });
  await enter(page, 2);
  await becomes(size, 'var(--size-body)');
  await sleep(200);
  assert.deepEqual(await page.evaluate(() => window.__set), []);
});

` + c.slice(b);
writeFileSync('e2e/overview.mjs', c);
