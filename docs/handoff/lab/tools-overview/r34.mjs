import { readFileSync, writeFileSync } from 'node:fs';
const f = 'e2e/overview.mjs'; let c = readFileSync(f, 'utf8');
const before = "check('the keyboard alone reaches every pool, the chance and the stages beside'";
if (!c.includes(before)) throw new Error('place');
c = c.replace(before, () => `// A change of game has the time of one frame, and what takes longer is seen as a jerk. Milliseconds depend on the PC, so these hold
// on to what makes it fit.
check('a change of game has little to build, and sets the names of its people once', { width: 2560, height: 1080, pictures: true }, async (page) => {
  for (const key of [2, 3, 1]) {
    await page.keyboard.press(\`Control+\${key}\`);
    await becomes(() => page.evaluate(() => document.documentElement.dataset.move ?? null), null); // the old page is gone
    await ready(page);
    const all = await page.locator('#page *').count();
    assert.ok(all < 400, \`\${GAMES[key - 1]} has \${all} elements\`);
  }
  await page.evaluate(() => {
    window.__set = [];
    new MutationObserver((all) => window.__set.push(...all.filter(({ target }) => target.matches('.figures')).map(({ target }) => target.style.getPropertyValue('--name-size'))))
      .observe(document.body, { subtree: true, attributes: true, attributeFilter: ['style'] });
  });
  await page.keyboard.press('Control+2');
  await becomes(() => page.evaluate(() => document.documentElement.dataset.move ?? null), null);
  await ready(page);
  await sleep(200);
  assert.deepEqual(await page.evaluate(() => window.__set), []);
});

check('nothing of the page is drawn with a gradient, for which the graphics card would build a program first', { width: 2560, height: 1080, query: '?slow=1', pictures: true }, async (page) => {
  const gradients = () => page.locator('#page *').evaluateAll((all) => all.filter((e) => !e.closest('.cut')).flatMap((e) => ['', '::before', '::after']
    .filter((part) => { const { backgroundImage, maskImage } = getComputedStyle(e, part); return /gradient/.test(backgroundImage + maskImage); }).map((part) => e.className + part)));
  for (const key of [2, 3, 1]) {
    await page.keyboard.press(\`Control+\${key}\`);
    await page.locator('#page .skeleton').first().waitFor();
    assert.deepEqual(await gradients(), []);
    await ready(page);
    assert.deepEqual(await gradients(), []);
  }
});

check('a picture is on a layer of its own, and not painted before it is decoded', { width: 1360, pictures: async () => { await sleep(600); return true; } }, async (page) => {
  const looks = () => stage(page).locator('.picture').evaluateAll((all) => all.map((one) => { const { visibility, willChange } = getComputedStyle(one); return \`\${visibility} \${willChange}\`; }));
  await becomes(looks, ['hidden opacity', 'hidden opacity']);
  await becomes(() => seen(page), PEOPLE);
  assert.deepEqual(await looks(), ['visible opacity', 'visible opacity']);
});

check('the pictures of the last game are held on to, so that nothing has to take them apart', { width: 1360, pictures: true }, async (page) => {
  await becomes(() => seen(page), PEOPLE);
  await page.keyboard.press('Control+3');
  await becomes(() => who(page), ['Remielle', 'Norma']);
  const devtools = await page.context().newCDPSession(page);
  const alive = async () => {
    await devtools.send('HeapProfiler.collectGarbage');
    const { result: { objectId: prototypeObjectId } } = await devtools.send('Runtime.evaluate', { expression: 'HTMLImageElement.prototype' });
    const { objects: { objectId } } = await devtools.send('Runtime.queryObjects', { prototypeObjectId });
    const { result: { value } } = await devtools.send('Runtime.callFunctionOn', { objectId, returnByValue: true, functionDeclaration: 'function () { return this.filter((image) => !image.isConnected).map((image) => image.src.split("/").slice(-2).join("/")); }' });
    return PEOPLE.filter((one) => value.includes(one));
  };
  await becomes(alive, PEOPLE);
});

${before}`);
writeFileSync(f, c);
