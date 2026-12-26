import { readFileSync, writeFileSync } from 'node:fs';
let c = readFileSync('e2e/overview.mjs', 'utf8');
const put = (a, b) => { if (!c.includes(a)) throw new Error(a); c = c.replace(a, () => b); };
put("check('without animations everything is there at once'", `/** Where something stands and how large it is, without what a transform does to it: "120,84,309,64". */
const NOTE_PLACES = () => {
  window.placeOf = (one) => {
    let x = 0, y = 0;
    for (let at = one; at; at = at.offsetParent) { x += at.offsetLeft; y += at.offsetTop; }
    return [x, y, one.offsetWidth, one.offsetHeight].join();
  };
  // Of every tab of the strip each place it has had, and of the dial where its outline stood and where it stands itself.
  const places = window.places = { tabs: {}, outline: '', dial: '' };
  const look = () => {
    for (const tab of document.querySelectorAll('#page [role=tab]')) {
      const place = window.placeOf(tab), all = places.tabs[tab.innerText.split('\\n').find((line) => /[a-z]/.test(line))] ??= [];
      if (all.at(-1) !== place) all.push(place);
    }
    const outline = document.querySelector('#pool-stage .ring'), dial = document.querySelector('#pool-stage .dial[role=img]');
    if (outline) places.outline = window.placeOf(outline);
    if (dial) places.dial = window.placeOf(dial);
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
};
/** Tabs that have moved, with every place they had. */
const moved = async (page) => Object.entries((await page.evaluate(() => window.places)).tabs).filter(([, all]) => all.length !== 1);

for (const [width, height] of [[1440, 900], [960, 1008]]) {
  for (const game of GAMES) check(\`what comes late moves nothing of \${game} in \${width} by \${height}\`, {
    width, height, query: '?slow=1', ...at(game), pictures: async () => { await sleep(300); return true; }, mock: NOTE_PLACES
  }, async (page) => {
    await ready(page);
    await settled(page);
    assert.deepEqual(await moved(page), []);
    const { outline, dial } = await page.evaluate(() => window.places);
    assert.equal(dial, outline, 'the dial stands where its outline stood');
  });

  check(\`the dial and the pulls saved stay where they are when the pool changes, in \${width} by \${height}\`, { width, height, still: true, mock: NOTE_PLACES }, async (page) => {
    for (const game of ['Genshin Impact', 'Honkai: Star Rail', 'Zenless Zone Zero']) {
      await page.getByRole('button', { name: game }).click();
      await page.getByRole('tablist', { name: \`Banners of \${game}\` }).waitFor();
      await ready(page);
      const places = [];
      for (const tab of await strip(page).getByRole('tab').all()) {
        await tab.click();
        await becomes(() => tab.getAttribute('aria-selected'), 'true');
        places.push(await page.evaluate(() => ['.dial[role=img]', '.saved'].map((what) => window.placeOf(document.querySelector(\`#pool-stage \${what}\`))).map((place) => place.split(',').slice(0, 3).join()).join(' ')));
      }
      assert.equal(new Set(places).size, 1, \`\${game}: \${places.join(' | ')}\`);
    }
  });
}

check('without animations everything is there at once'`);
writeFileSync('e2e/overview.mjs', c);
