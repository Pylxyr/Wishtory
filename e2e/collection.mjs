// Collection in a real browser, on the mock. `npm run e2e:collection -- <words>` runs the checks whose name has them.
import assert from 'node:assert/strict';
import { becomes, check, checkSizes, finish } from './checks.mjs';
import { misfits, sleep } from './harness.mjs';

const GAMES = ['genshin', 'star_rail', 'zenless'];
const at = (game = 'genshin', more = {}) => ({ ...more, store: { 'wishtory.page': 'collection', 'wishtory.game': game, ...more.store } });
const SMALL = { width: 640, height: 480 }, USUAL = { width: 1440, height: 900 };

const faces = (page) => page.getByRole('listbox', { name: 'Collection' }).getByRole('option');
const chosen = (page) => page.locator('.wall [aria-selected=true]');
const focused = (page) => page.evaluate(() => document.activeElement?.ariaLabel ?? document.activeElement?.tagName);
const onStage = (page) => page.locator('.words h2').innerText();
/** The first words of a face's label are its name, and names have commas too. */
const stands = (page) => becomes(async () => (await chosen(page).getAttribute('aria-label')).startsWith(`${await onStage(page)}, `), true);

for (const game of GAMES) for (const scheme of ['dark', 'light']) {
  checkSizes(`fits every window: ${game}, ${scheme}`, at(game, { scheme, still: true, shots: `e2e/out/collection/size-${game}-${scheme}`, act: (page) => faces(page).first().waitFor() }));
}

// Somebody with free copies has more in the game than here, and must not think that it was counted wrong.
for (const game of GAMES) for (const [size, window] of [['small', SMALL], ['usual', USUAL]]) {
  check(`says that free copies are not counted: ${game}, ${size} window`, at(game, { ...window, still: true }), async (page) => {
    await faces(page).first().waitFor();
    const note = page.getByText(size === 'small' ? 'From your pulls only, without free copies.'
      : `Counts saved pulls, not what came free from ${game === 'genshin' ? 'events, shops or a Stella Fortuna' : 'events or shops'}.`, { exact: true });
    assert.ok(await note.evaluate((p) => {
      const { left, right, top, bottom } = p.getBoundingClientRect();
      return [left + 2, right - 2].every((x) => [top + 2, bottom - 2].every((y) => p === document.elementFromPoint(Math.min(x, left + 200), y))) && bottom < innerHeight;
    }), 'in view and under nothing');
    if (size === 'small') await faces(page).first().click();
    assert.match(await page.locator('.level').innerText(), /from your pulls/);
    assert.deepEqual(await misfits(page), []);
  });
}

check('arrow keys walk through every shelf, and the stage follows', at('genshin', USUAL), async (page) => {
  await faces(page).first().waitFor();
  await stands(page);
  const first = await onStage(page);
  await chosen(page).focus();
  const seen = new Set([first]);
  for (const key of ['ArrowRight', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'End']) {
    await page.keyboard.press(key);
    await stands(page);
    assert.equal(await focused(page), await chosen(page).getAttribute('aria-label'));
    seen.add(await onStage(page));
  }
  assert.equal(seen.size, 7);
  const last = await chosen(page).boundingBox();
  assert.ok(last.y > 0 && last.y + last.height <= 900, 'the last face was scrolled into view');
  await page.keyboard.press('Home');
  await stands(page);
  assert.equal(await onStage(page), first);
  assert.equal(await faces(page).evaluateAll((all) => all.filter((one) => one.tabIndex === 0).length), 1);
});

check('a held key never leaves the last picture under the next name', at('star_rail', USUAL), async (page) => {
  await faces(page).first().waitFor();
  await sleep(600);
  await chosen(page).focus();
  await page.evaluate(() => {
    window.wrong = [];
    let name = '', url = '', since = 0;
    const each = (now) => {
      const next = document.querySelector('.words h2').textContent, img = document.querySelector('.figure .visible img');
      if (next !== name) { name = next; if (img && img.src === url) since ||= now; }
      if (img?.src !== url) { url = img?.src; since = 0; }
      if (since && now - since > 200) { window.wrong.push(name); since = 0; }
      window.ends = requestAnimationFrame(each);
    };
    each(performance.now());
  });
  for (let i = 0; i < 60; i++) { await page.keyboard.down('ArrowRight'); await sleep(30); }
  await page.keyboard.up('ArrowRight');
  await sleep(400);
  assert.deepEqual(await page.evaluate(() => window.wrong), []);
  await stands(page);
});

check('a small window opens the stage over the wall and goes back to the same face', at('zenless', { ...SMALL, still: true }), async (page) => {
  await page.locator('.face img.visible').nth(2).waitFor();
  await faces(page).nth(2).click();
  await page.locator('.words h2').waitFor();
  const name = await onStage(page);
  assert.equal(await focused(page), 'Back to the wall');
  assert.equal(await faces(page).count(), 0, 'the wall under it is nobody’s');
  await becomes(() => page.locator('.wall :is(img, canvas, .ledge)').filter({ visible: true }).count(), 0); // no picture of it shines through
  assert.deepEqual(await misfits(page), []);
  await page.keyboard.press('ArrowRight');
  await becomes(async () => await onStage(page) !== name, true);
  const next = await onStage(page);
  await page.keyboard.press('Escape');
  await becomes(async () => (await focused(page))?.startsWith(`${next}, `), true);
  assert.equal(await page.locator('.words').count(), 0);
  await page.keyboard.press('Enter');
  await becomes(() => onStage(page), next);
});

check('search, nothing found, and the way back', at('genshin', USUAL), async (page) => {
  await faces(page).first().waitFor();
  const all = await faces(page).count();
  await faces(page).nth(3).click();
  const name = await onStage(page);
  await page.keyboard.press('Control+f');
  await becomes(() => page.evaluate(() => document.activeElement?.type), 'search');
  await page.keyboard.type('zzz');
  await page.getByRole('heading', { name: 'Nobody and nothing named “zzz”' }).waitFor();
  assert.equal(await onStage(page), name, 'the stage keeps the last one');
  await page.getByRole('tab', { name: 'Overview' }).click();
  await page.locator('#page-tab-overview[aria-selected=true]').waitFor();
  await page.getByRole('tab', { name: 'Collection' }).click();
  await page.getByRole('button', { name: 'Clear filters' }).click();
  await becomes(() => faces(page).count(), all);
  assert.equal(await onStage(page), name);
  await stands(page);
});

check('a slow answer moves nothing', at('genshin', { ...USUAL, still: true, mock: () => {
  window.__wishtoryMock = { get_insights: async (_, real) => { await new Promise((done) => { window.release = done; }); return real(); } };
} }), async (page) => {
  await page.waitForFunction(() => !!window.release);
  await page.locator('.outline .ledge').first().waitFor();
  const boxes = () => page.evaluate(() => ['.tools', '.counted', '.wall', '.wall .five .ledge', '.stage .floor'].map((q) => { const { x, y } = document.querySelector(q).getBoundingClientRect(); return [q, Math.round(x), Math.round(y)]; }));
  const before = await boxes();
  await page.evaluate(() => window.release());
  await faces(page).first().waitFor();
  assert.deepEqual(await boxes(), before);
});

check('a failed answer says so once and can be asked for again', at('genshin', { ...USUAL, mock: () => {
  window.__wishtoryMock = { get_insights: () => { throw { code: 'database', message: 'The file is busy.' }; } };
} }), async (page) => {
  await page.getByText('The collection could not be loaded').waitFor();
  assert.equal(await page.locator('#page .skeleton').count(), 0);
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await page.getByRole('button', { name: 'Try again' }).click();
  await faces(page).first().waitFor();
  await page.getByRole('group', { name: 'You have 17 at 5★.' }).waitFor();
});

for (const [name, query] of [['no pulls', '?pulls=0'], ['no account', '?accounts=0']]) {
  check(`${name}: what will stand here`, at('zenless', { ...SMALL, query }), async (page) => {
    await page.getByRole('heading', { name: 'Your first A-Rank or S-Rank from a pull will stand here' }).waitFor();
    await page.getByRole('button', { name: 'Refresh from Zenless' }).waitFor();
    assert.deepEqual(await misfits(page), []);
  });
}

await finish();
