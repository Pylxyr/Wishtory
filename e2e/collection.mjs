// Collection in a real browser, on the mock. `npm run e2e:collection -- <words>` runs the checks whose name has them.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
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

/**
 * What is wrong with the painting, or the thing of that `kind`, on the stage: a part of it that cannot be seen, or room it does not use. Where its paint ends on the
 * screen, read from the file itself, against what may be drawn on.
 */
const fault = (page, kind = 'painting') => page.locator(`.figure .${kind}.visible img`).evaluate(async (img) => {
  const read = Object.assign(new Image(), { crossOrigin: 'anonymous', src: img.src });
  await read.decode();
  const across = 256, high = Math.round(across * read.naturalHeight / read.naturalWidth), pen = new OffscreenCanvas(across, high).getContext('2d');
  pen.drawImage(read, 0, 0, across, high);
  const { data } = pen.getImageData(0, 0, across, high), seen = [];
  for (let i = 0; i < across * high; i++) if (data[i * 4 + 3] > 100) seen.push([i % across, Math.floor(i / across)]);
  const file = img.getBoundingClientRect(), on = (at, size, share) => at + size * share;
  const [xs, ys] = [0, 1].map((axis) => seen.map((point) => point[axis]).sort((a, b) => a - b)).map((all) => [all[0], all.at(-1) + 1]);
  const paint = { left: on(file.left, file.width, xs[0] / across), right: on(file.left, file.width, xs[1] / across), top: on(file.top, file.height, ys[0] / high), bottom: on(file.top, file.height, ys[1] / high) };
  const layer = img.closest('.picture'), room = layer.getBoundingClientRect(), edge = parseFloat(getComputedStyle(layer).overflowClipMargin) || 0;
  const over = [room.left - paint.left, paint.right - room.right, room.top - paint.top, paint.bottom - room.bottom].map((far) => Math.round(far));
  if (getComputedStyle(layer).maskImage !== 'none' || over.some((far) => far > edge) || paint.left < 0 || paint.right > innerWidth) return `cut at ${innerWidth}x${innerHeight}: left, right, top, bottom ${over}`;
  const spare = Math.min(-over[0] - over[1], -over[2] - over[3]) / room.height;
  return spare < 0.04 ? null : `could be larger at ${innerWidth}x${innerHeight}, by ${spare.toFixed(2)}`;
});
/** A small window shows the wall alone. */
async function whole(page) {
  if (await page.locator('.figure').count()) await becomes(() => fault(page), null);
}
// A W-Engine or a Bangboo can be as wide as it is high, and the stage is higher than wide: then its width decides how large it is.
check('a wide W-Engine stands whole on the stage', at('zenless', { ...USUAL, still: true, pictures: 'drawn' }), async (page) => {
  await page.getByRole('group', { name: 'Show' }).getByText('W-Engines').click();
  await faces(page).first().click();
  await becomes(() => fault(page, 'thing'), null);
});
/** The widest painting there is, twice as wide as it is high. */
const WIDEST = 'Columbina';
for (const game of GAMES) for (const scheme of ['dark', 'light']) {
  checkSizes(`fits every window, and the painting is whole: ${game}, ${scheme}`, at(game, { scheme, still: true, oneScreen: true, shots: `e2e/out/collection/size-${game}-${scheme}`, act: async (page) => {
    await faces(page).first().waitFor();
    if (game === 'genshin' && scheme === 'dark' && await page.locator('.figure').count()) {
      await faces(page).and(page.locator(`[aria-label^=${WIDEST}]`)).click();
      await becomes(() => onStage(page), WIDEST);
      await sleep(500);
    }
    if (game !== 'zenless') await whole(page); // its figures are cut out along their outline and have no painting around them
  } }));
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

/** The large files, which only a stage asks for. The wall has the small ones. */
const LARGE = /Gacha_AvatarImg|AvatarDrawCard|IconRole\d|Gacha_EquipIcon|characters\/full/;
/**
 * Clicks `face` and looks at the stage frame by frame. From 160 ms on, give or take two frames of this PC, nothing of the
 * picture that stood there may be seen, and something else must be. Answers with what was seen where that is not so.
 */
async function afterClick(page, face) {
  await face.scrollIntoViewIfNeeded();
  await page.evaluate(() => {
    const seen = () => [...document.querySelectorAll('.figure .picture')].filter((one) => getComputedStyle(one).visibility === 'visible' && Number(getComputedStyle(one).opacity) > 0.02)
      .map((one) => one.querySelector('img')?.src ?? 'a copy');
    const before = seen();
    window.looked = null;
    addEventListener('click', () => {
      const from = performance.now(), frames = [];
      const look = () => {
        const now = seen();
        frames.push({ at: Math.round(performance.now() - from), last: now.some((one) => before.includes(one)), next: now.some((one) => !before.includes(one)) });
        if (frames.at(-1).at < 900) requestAnimationFrame(look); else window.looked = frames;
      };
      requestAnimationFrame(look);
    }, { capture: true, once: true });
  });
  await face.click();
  await page.waitForFunction(() => window.looked);
  const frames = await page.evaluate(() => window.looked);
  const due = 160 + 2 * Math.max(...frames.map(({ at }, i) => at - (frames[i - 1]?.at ?? 0)));
  assert.ok(frames.at(-1).at > due, `frames too far apart to tell: ${due}`);
  return frames.filter(({ at, last, next }) => at >= due && (last || !next)).slice(0, 3);
}
for (const game of GAMES) for (const [size, window] of [['small', SMALL], ['usual', USUAL]]) {
  check(`160 ms after a click the stage is the new one's alone, however late the picture: ${game}, ${size} window`, at(game, window), async (page) => {
    await faces(page).first().waitFor();
    if (size === 'usual') await page.locator('.figure .picture.visible img').waitFor();
    let late = 0;
    await page.route(LARGE, async (route) => { await sleep(late); await route.continue().catch(() => {}); });
    const people = page.locator('.wall .character [role=option]');
    for (const [i, ms] of [0, 150, 600].entries()) {
      late = ms;
      const face = people.nth(6 * (i + 1)); // too far from the last one to have been fetched ahead
      await face.locator('img.visible').waitFor();
      assert.deepEqual(await afterClick(page, face), [], `pictures ${ms} ms late`);
      if (size === 'small') {
        await page.keyboard.press('Escape');
        await page.locator('.figure').waitFor({ state: 'detached' });
      }
    }
  });
}

/** What of the list of dates cannot be read: words that end under the scroll bar or past it, or run into the next ones. */
const cutInList = (page) => page.locator('.dates .box').evaluate((box) => {
  const end = box.getBoundingClientRect().left + box.clientWidth;
  /** Where the words that are seen begin and end. */
  const words = (cell) => {
    const texts = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT), all = [];
    while (texts.nextNode()) if (texts.currentNode.data.trim() && !texts.currentNode.parentElement.closest('.visually-hidden')) {
      const range = document.createRange();
      range.selectNodeContents(texts.currentNode);
      all.push(range.getBoundingClientRect());
    }
    return { left: Math.min(...all.map(({ left }) => left)), right: Math.max(...all.map(({ right }) => right)) };
  };
  return [...box.querySelectorAll('.row:not([hidden]) .arrival')].flatMap((line) => [...line.children].map(words)
    .flatMap(({ right }, i, all) => (right > (all[i + 1] ? all[i + 1].left - 1 : end + 0.5) ? [line.children[i].textContent.trim()] : [])));
});
/** What is wrong with the name on the stage: a word of it broken in two, or under the cross that leads back to the wall. */
const nameFault = (page) => page.locator('.words h2').evaluate((h2) => {
  const cross = document.querySelector('.back')?.getBoundingClientRect(), text = h2.firstChild;
  return [...text.data.matchAll(/[^\s-]+-?/g)].flatMap(({ 0: word, index }) => {
    const range = document.createRange();
    range.setStart(text, index);
    range.setEnd(text, index + word.length);
    const rects = [...range.getClientRects()];
    if (new Set(rects.map(({ top }) => Math.round(top))).size > 1) return [`"${word}" is broken`];
    return cross && rects.some((r) => r.right > cross.left && r.left < cross.right && r.bottom > cross.top && r.top < cross.bottom) ? [`"${word}" lies under the cross`] : [];
  });
});
/** Whether the list shows fewer lines than it must, where there are as many: three, and two under a name or a level that takes two lines. */
const shortList = (page) => page.locator('.dates .box').evaluate((box) => {
  const row = box.querySelector('.row:not([hidden])');
  const twice = ['.words h2', '.level'].some((q) => { const words = document.querySelector(q); return words.clientHeight > 1.5 * parseFloat(getComputedStyle(words).lineHeight); });
  const lines = Math.floor(box.clientHeight / row.getBoundingClientRect().height + 0.01), least = Math.min(Number(row.getAttribute('aria-setsize')), twice ? 2 : 3);
  return lines < least ? [`${lines} lines of the list, not ${least}`] : [];
});
/** Long names that the first 50,000 pulls of each game have. */
const LONG = { genshin: ['Narzissenkreuz', 'Calamity'], star_rail: ['Incessant', 'Remembrance'], zenless: ['Metanukimorphosis', 'Myriad'] };
/** Waits until what was changed has been laid out. */
const drawn = (page) => page.evaluate(() => new Promise((done) => { requestAnimationFrame(() => requestAnimationFrame(done)); }));
// With 50,000 pulls the first ones have many copies, and lost some of them.
for (const game of GAMES) {
  check(`nothing on the stage is cut, with scroll bars shown: ${game}`, at(game, { ...SMALL, still: true, bars: true, query: '?pulls=50000' }), async (page) => {
    await faces(page).first().waitFor();
    for (const [width, height] of [[640, 480], [760, 520], [960, 504], [1280, 720], [1640, 480]]) {
      await page.setViewportSize({ width, height });
      await drawn(page);
      const people = page.locator('.wall [role=option]'), first = [0, 1, 2, 3, 4, 5].map((i) => page.locator('.wall .five [role=option]').nth(i));
      for (const face of [...first, ...LONG[game].map((name) => people.and(page.locator(`[aria-label*="${name}"]`)).first())]) {
        await face.click();
        await page.locator('.dates time').first().waitFor();
        await drawn(page);
        const where = `${width}x${height}, ${await onStage(page)}`;
        assert.deepEqual([...await cutInList(page), ...await nameFault(page), ...await shortList(page)], [], where);
        if (await page.locator('.back').count()) {
          await page.keyboard.press('Escape');
          await page.locator('.stage').waitFor({ state: 'detached' });
        }
      }
    }
  });
}

// Only a 5★ has its name under its face, which is as narrow as its shelf. A word of a name is not broken in two by that.
const { items } = JSON.parse(readFileSync('catalog/catalog.json', 'utf8'));
const IN_CATALOG = { genshin: 'hk4e', star_rail: 'hkrpg', zenless: 'nap' };
/** Which words of these names would be broken under the narrowest face that has a name. */
const brokenUnder = (page, names) => page.locator('.wall .five .name').evaluateAll((all, names) => {
  const narrow = all.reduce((a, b) => (b.clientWidth < a.clientWidth ? b : a)), was = narrow.textContent;
  const broken = names.flatMap((name) => {
    narrow.textContent = name;
    return [...name.matchAll(/[^\s-]+-?/g)].filter(({ 0: word, index }) => {
      const range = document.createRange();
      range.setStart(narrow.firstChild, index);
      range.setEnd(narrow.firstChild, index + word.length);
      return new Set([...range.getClientRects()].map(({ top }) => Math.round(top))).size > 1;
    }).map(([word]) => word);
  });
  narrow.textContent = was;
  return [...new Set(broken)];
}, names);
/** Whether the name under the last face of a row can be seen to its end: the wall and its shelves clip what reaches too far. */
const endsWhole = (page) => page.locator('.wall .five .name').evaluateAll((all) => {
  const right = (name) => name.getBoundingClientRect().right;
  const last = all.reduce((a, b) => (right(b) > right(a) ? b : a));
  last.scrollIntoView({ block: 'center' });
  return document.elementFromPoint(right(last) - 1, last.getBoundingClientRect().top + 2) === last;
});
for (const game of GAMES) {
  check(`no name under a face is broken inside a word, with scroll bars shown: ${game}`, at(game, { ...SMALL, still: true, bars: true, query: '?pulls=50000' }), async (page) => {
    const names = items.filter((item) => item.game === IN_CATALOG[game] && item.rarity === 5).map((item) => item.name);
    await page.locator('.wall .five .name').first().waitFor();
    await page.evaluate(() => document.fonts.ready);
    for (const [width, height] of [[700, 520], [1366, 768], [2560, 1440]]) {
      await page.setViewportSize({ width, height });
      await drawn(page);
      assert.deepEqual(await brokenUnder(page, names), [], `${width}x${height}`);
      assert.ok(await endsWhole(page), `the last name of a row is cut beside the scroll bar at ${width}x${height}`);
    }
  });
}

// The check of this file fails on whatever Svelte warns of.
check('another game is opened while a large picture is on its way', at('genshin', USUAL), async (page) => {
  await faces(page).first().waitFor();
  await page.locator('.figure .picture.visible img').waitFor();
  let arrive;
  const held = new Promise((done) => { arrive = done; }), asked = [];
  await page.route(LARGE, async (route) => {
    asked.push(route.request().url());
    await held;
    await route.continue().catch(() => {});
  });
  await faces(page).nth(12).click();
  await becomes(() => asked.length > 0, true);
  await page.keyboard.press('Control+2');
  await becomes(() => page.locator('main h1').innerText(), 'Honkai: Star Rail');
  const came = page.waitForEvent('requestfinished', (request) => request.url() === asked[0]);
  arrive();
  await came;
  await sleep(500); // it is unpacked and measured first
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
  await page.getByRole('group', { name: 'You have 17 at 5★.' }).waitFor();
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

check('a painting whose edges are found late is as large as the others all the same', at('genshin', { ...USUAL, still: true, mock: () => {
  const { postMessage } = Worker.prototype;
  Worker.prototype.postMessage = function (...all) { setTimeout(() => postMessage.apply(this, all), 1500); };
} }), whole);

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
});

for (const [name, query] of [['no pulls', '?pulls=0'], ['no account', '?accounts=0']]) {
  check(`${name}: what will stand here`, at('zenless', { ...SMALL, query }), async (page) => {
    await page.getByRole('heading', { name: 'Your first A-Rank or S-Rank from a pull will stand here' }).waitFor();
    await page.getByRole('button', { name: 'Refresh from Zenless' }).waitFor();
    assert.deepEqual(await misfits(page), []);
  });
}

await finish();
