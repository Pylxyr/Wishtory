import { readFileSync, writeFileSync } from 'node:fs';
let c = readFileSync('e2e/overview.mjs', 'utf8');
const from = c.indexOf("for (const [how, then] of [['before the next one has come'"), to = c.indexOf("check('without the picture host the page stands on initials");
if (from < 0 || to < 0) throw new Error('moved');
c = c.slice(0, from) + `/** A picture host that keeps the pictures that match \`held\` until \`open()\`, and notes what it was asked for. */
const host = (held) => {
  const asked = [];
  let shut = true;
  return { asked, open: () => { shut = false; }, shut: () => { shut = true; }, pictures: async (url) => { asked.push(url); while (shut && held.test(url)) await sleep(10); return true; } };
};
const rightAndWhole = async (page) => {
  await becomes(() => seen(page), PEOPLE);
  await becomes(() => stage(page).locator('.picture').count(), 2);
  await becomes(() => stage(page).locator('.picture').evaluateAll((all) => all.map((one) => getComputedStyle(one).opacity)), ['1', '1']);
  assert.deepEqual(await holes(page), []);
};

const weapons = host(/Gacha_EquipIcon/);
check('a picture that changes back before the next one has come is the right one and leaves no hole', { width: 1360, pictures: weapons.pictures }, async (page) => {
  await becomes(() => seen(page), PEOPLE);
  await sleep(400); // they have faded in
  await watch(page);
  await pool(page, 'Weapon').click();
  await sleep(100);
  await pool(page, 'Character').click();
  weapons.open();
  await rightAndWhole(page);
});

check('a picture that changes back while the next one fades in is the right one and leaves no hole', { width: 1360, pictures: true }, async (page) => {
  await becomes(() => seen(page), PEOPLE);
  await sleep(400);
  await watch(page);
  // Within the page, where a click comes in the frame it is meant for.
  const both = await page.evaluate(() => new Promise((done) => {
    const tab = (pool) => document.getElementById(\`pool-stage-tab-\${pool}\`), start = performance.now();
    tab('weapon').click();
    const look = () => {
      const next = document.querySelector('#pool-stage .picture.visible.thing'), share = next ? Number(getComputedStyle(next).opacity) : 0;
      if (share > 0.2 || performance.now() - start > 5000) { done(share < 0.9 && document.querySelectorAll('#pool-stage .picture').length === 4); tab('character').click(); }
      else requestAnimationFrame(look);
    };
    look();
  }));
  assert.ok(both, 'the click came in the middle of the change');
  await rightAndWhole(page);
});

const people = host(/AvatarImg/);
check('nobody stands under the name of somebody else for long', { width: 1360, pictures: people.pictures, prefs: { poolOf: { genshin: 'weapon' } } }, async (page) => {
  await becomes(() => seen(page), THINGS);
  await sleep(400);
  await watch(page);
  const wrong = await page.evaluate(() => new Promise((done) => {
    const start = performance.now();
    document.getElementById('pool-stage-tab-character').click();
    const look = () => { if (!document.querySelector('#pool-stage .picture.visible') || performance.now() - start > 5000) done(performance.now() - start); else requestAnimationFrame(look); };
    look();
  }));
  assert.ok(wrong < 550, \`the weapons stood there for \${Math.round(wrong)} ms\`);
  await becomes(() => who(page), ['Anastasya', 'Danica']);
  await becomes(() => seen(page), ['A', 'D']);
  people.open();
  await becomes(() => seen(page), PEOPLE);
  assert.deepEqual(await holes(page), []);
});

const first = host(/AvatarImg_Danica/), all = host(/Gacha_/);
check('what is on the stage comes first, and then the pictures of the other pools before anybody asks for them', { width: 1360, pictures: async (url) => (await first.pictures(url)) && (all.asked.length ? all.pictures(url) : true) }, async (page) => {
  const large = () => first.asked.filter((url) => /Gacha_/.test(url)).map((url) => url.split('/').pop());
  await becomes(async () => (await seen(page))[0], PEOPLE[0]);
  await sleep(500);
  assert.deepEqual([...new Set(large())].sort(), PEOPLE.map((one) => one.split('/').pop()).sort());
  first.open();
  await becomes(async () => { const before = first.asked.length; await sleep(400); return first.asked.length === before; }, true);
  all.asked.push('from here on nothing new comes');
  for (const [name, there] of [['Weapon', THINGS], ['Standard', ['ui/UI_Gacha_AvatarImg_Mona.png']], ['Character', PEOPLE]]) {
    await pool(page, name).click();
    await becomes(() => seen(page), there);
  }
});

` + c.slice(to);
writeFileSync('e2e/overview.mjs', c);
