// Checks what every page stands on, in a real browser on the mock: moving between games, accounts and pages, the
// keyboard, and focus. Run `npm run e2e:shell`; words after `--` run only the checks whose name has them, and E2E_URL
// uses a server that is already running. E2E_SLOTS=4 leaves more of the PC to others.
import assert from 'node:assert/strict';
import { availableParallelism } from 'node:os';
import { atEverySize, misfits, openBrowser, startApp } from './harness.mjs';

const app = await startApp();
let failed = 0, ran = 0;

const queue = [];
/** Puts a check in line. Each opens a browser of its own, so they run side by side; `slots` is how much of the PC one takes. */
const later = (name, slots, run) => queue.push({ name, slots, run });

/** A check in a window of its own. */
const check = (name, { query = '', mock, ...options }, run) => later(name, 1, async (shot) => {
  const { browser, page, errors } = await openBrowser({ init: mock, ...options });
  try {
    await page.goto(`${app.url}/${query}`);
    await page.locator('#page h2').first().waitFor();
    await run(page);
    assert.deepEqual(errors, []);
  } catch (e) {
    await page.screenshot({ path: shot }).catch(() => {});
    throw e;
  } finally { await browser.close(); }
});

/** Runs what is in line, the large ones first so that none is left over at the end. */
async function runAll(only) {
  const waiting = queue.filter(({ name }) => name.includes(only)).sort((a, b) => b.slots - a.slots);
  if (!waiting.length) { failed++; console.log(`FAIL no check has "${only}" in its name`); }
  const running = new Set();
  let free = Math.max(3, Number(process.env.E2E_SLOTS) || Math.min(8, availableParallelism() >> 1));
  while (waiting.length || running.size) {
    const next = waiting.findIndex(({ slots }) => slots <= free);
    if (next < 0) { await Promise.race(running); continue; }
    const [{ name, slots, run }] = waiting.splice(next, 1);
    free -= slots;
    const done = run(`e2e/out/failed-${queue.findIndex((q) => q.name === name) + 1}.png`).then(
      () => { ran++; console.log(`ok   ${name}`); },
      (e) => { failed++; console.log(`FAIL ${name}\n     ${String(e.message).split('\n').slice(0, 20).join('\n     ')}`); }
    ).then(() => { free += slots; running.delete(done); });
    running.add(done);
  }
}

const tab = (page, name) => page.getByRole('tablist').first().getByRole('tab', { name });
const heading = (page) => page.locator('main h1').first();
const focused = (page) => page.evaluate(() => { const e = document.activeElement; return e.id || e.getAttribute('aria-label') || e.textContent.trim(); });
/** How often the page has called a command. */
const calls = (page, cmd) => page.evaluate((cmd) => window.__wishtoryCalls.filter((c) => c.cmd === cmd).length, cmd);
/** Waits for what `read` gives to become `value`. */
async function becomes(read, value) {
  let last;
  for (let i = 0; i < 80; i++) {
    last = await read();
    if (JSON.stringify(last) === JSON.stringify(value)) return;
    await new Promise((r) => setTimeout(r, 25));
  }
  assert.deepEqual(last, value);
}

check('every page can be reached and shows itself', {}, async (page) => {
  for (const name of ['History', 'Insights', 'Collection', 'Overview']) {
    await tab(page, name).click();
    await becomes(() => page.locator('#page h2').first().textContent(), name);
  }
  await page.getByRole('button', { name: /^Open settings/ }).click();
  await becomes(() => heading(page).textContent(), 'Wishtory');
  for (const [name, title = name] of [['Import and export'], ['Accounts'], ['Settings', 'Look'], ['About']]) {
    await tab(page, name).click();
    await becomes(() => page.locator('#page h2').first().textContent(), title);
  }
  await page.getByRole('button', { name: 'Zenless Zone Zero' }).click();
  await becomes(() => heading(page).textContent(), 'Zenless Zone Zero');
  await becomes(() => tab(page, 'Overview').getAttribute('aria-selected'), 'true');
});

// Every answer is stamped with the account it was asked for, and the page is read on every frame.
const stamped = () => {
  window.__wishtoryMock = { get_pity: async (args, real) => (await real()).map((p) => ({ ...p, label: args.uid })) };
  window.__frames = [];
  const look = () => {
    const account = document.querySelector('[data-account]')?.dataset.account;
    const label = document.querySelector('[data-pity]')?.textContent.split(':')[0];
    if (account) window.__frames.push([account, label ?? null]);
    requestAnimationFrame(look);
  };
  look();
};
for (const [name, options] of [['with view transitions', {}], ['with animations off', { prefs: { motion: false } }]]) {
  check(`ten quick switches never show another account, ${name}`, { query: '?gallery&slow=1', mock: stamped, ...options }, async (page) => {
    await page.locator('[data-account]').waitFor();
    for (const n of [2, 3, 1, 2, 1, 3, 2, 1, 3, 2]) {
      await page.keyboard.press(`Control+${n}`);
      await page.waitForTimeout(60 + n * 45);
    }
    await becomes(() => heading(page).textContent(), 'Honkai: Star Rail');
    await page.locator('[data-pity]').waitFor();
    await page.waitForTimeout(1200); // until the slowest answer has arrived as well
    const frames = await page.evaluate(() => window.__frames);
    const wrong = frames.filter(([account, label]) => label !== null && label !== account);
    assert.deepEqual(wrong, []);
    const seen = new Set(frames.map(([account]) => account));
    assert.equal(seen.size, 3);
    assert.ok(frames.some(([, label]) => label === null), 'a loading state was seen');
    assert.deepEqual(frames.at(-1), ['702468135', '702468135']);
  });
}

check('two clicks in one moment end where the last one pointed', {}, async (page) => {
  await page.evaluate(() => {
    const click = (name) => document.querySelector(`button[aria-label="${name}"]`).click();
    click('Honkai: Star Rail'); click('Zenless Zone Zero'); click('Genshin Impact'); click('Zenless Zone Zero');
  });
  await becomes(() => heading(page).textContent(), 'Zenless Zone Zero');
  await page.waitForTimeout(500);
  await becomes(() => page.evaluate(() => document.documentElement.dataset.move ?? 'ended'), 'ended');
  assert.equal(await heading(page).textContent(), 'Zenless Zone Zero');
});

check('quick picks end on the account that was picked last, in the game it belongs to', {}, async (page) => {
  const pick = (picks) => page.evaluate(async (picks) => {
    const { session, prefs } = await import('/src/lib/state/index.ts');
    await Promise.all(picks.map((p) => (p.startsWith('game:') ? session.openGame(p.slice(5)) : session.pickAccount(p))));
    return [session.game, session.account.uid, { ...prefs.accountOf }];
  }, picks);
  assert.deepEqual(await pick(['700246813', '812345678']), ['genshin', '812345678', { genshin: '812345678' }]);
  assert.deepEqual(await pick(['700246813', '812345678', '700246813']), ['genshin', '700246813', { genshin: '700246813' }]);
  // Picked while the next game is already on its way: it belongs to the game whose accounts were on offer.
  assert.deepEqual(await pick(['game:star_rail', '812345678']), ['star_rail', '702468135', { genshin: '812345678' }]);
});

check('nobody is told that there is no account while the accounts are still loading', { query: '?slow=1', init: () => {
  window.__said = new Set();
  const look = () => { window.__said.add(document.querySelector('header')?.innerText.replace(/\s+/g, ' ')); requestAnimationFrame(look); };
  look();
} }, async (page) => {
  await page.getByRole('button', { name: /^Account:/ }).waitFor();
  const said = await page.evaluate(() => [...window.__said].filter(Boolean));
  assert.ok(said.length > 1 && said.some((text) => text.includes('Lumine')), said.join(' | '));
  assert.deepEqual(said.filter((text) => text.includes('No account')), []);
});

/** The colour of points on the screen as it is drawn, as [red, green, blue]. */
async function colourAt(page, points) {
  const png = (await page.screenshot()).toString('base64');
  return page.evaluate(async ([png, points]) => {
    const picture = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
    const canvas = new OffscreenCanvas(picture.width, picture.height).getContext('2d');
    canvas.drawImage(picture, 0, 0);
    return points.map(([x, y]) => [...canvas.getImageData(Math.floor(x), Math.floor(y), 1, 1).data.slice(0, 3)]);
  }, [png, points]);
}
const alike = (a, b) => a.every((v, i) => Math.abs(v - b[i]) < 12);

check('each game keeps its own hand: tiles, corners, marks, lines and one line for title and tabs', { prefs: { mode: 'dark' } }, async (page) => {
  const tiles = () => page.evaluate(() => [...document.querySelectorAll('.rail .game')].map((t) => {
    const { fontFamily, borderRadius, color } = getComputedStyle(t);
    return { face: fontFamily.split(',')[0], borderRadius, cut: getComputedStyle(t).getPropertyValue('--cut-control'), on: t.ariaCurrent === 'page', color };
  }));
  const seen = [], marks = [], faces = ['Philosopher', '"Josefin Sans Variable"', '"Dela Gothic One"'];
  for (const [i, cut] of [false, true, false].entries()) {
    await page.keyboard.press(`Control+${i + 1}`);
    await becomes(() => page.evaluate(() => document.querySelector('.rail .game[aria-current]').ariaLabel === document.querySelector('h1').textContent && !document.documentElement.dataset.move), true);
    await page.mouse.move(640, 500);
    const rail = await tiles();
    assert.deepEqual(rail.map((t) => t.face), faces);
    assert.equal(new Set(rail.map((t) => t.borderRadius)).size, 3);
    seen.push(rail.map((t) => (t.on ? null : t.color)));
    marks.push(await page.evaluate(() => { const m = getComputedStyle(document.querySelector('[role=tab][aria-selected=true]'), '::after'); return `${m.width.slice(0, 2)} ${m.height} ${m.clipPath.slice(0, 7)}`; }));
    // The corner of the main button is cut in Star Rail only, and the ring around it is whole.
    const button = page.getByRole('button', { name: 'Refresh' });
    await button.focus(); await page.keyboard.press('Shift+Tab'); await page.keyboard.press('Tab');
    const { x, y, width } = await button.boundingBox(), right = x + width;
    const [corner, inside, ring, above] = await colourAt(page, [[right - 2, y + 1], [right - 14, y + 12], [right - 2, y - 3], [right - 60, y - 3]]);
    if (i > 0) assert.equal(alike(corner, inside), !cut, `the corner in game ${i + 1}`);
    if (i > 0) assert.ok(alike(ring, inside) && alike(above, inside), `the ring in game ${i + 1}: ${ring} ${above} ${inside}`);
    const lines = await page.evaluate(() => ['h1', '[role=tab]'].map((s) => {
      const foot = Object.assign(document.createElement('span'), { style: 'display:inline-block;width:0;height:0' });
      document.querySelector(s).prepend(foot);
      const { bottom } = foot.getBoundingClientRect();
      foot.remove();
      return bottom;
    }));
    assert.ok(Math.abs(lines[0] - lines[1]) <= 1, `title and tabs stand on ${lines}`);
  }
  assert.equal(new Set(marks).size, 3, marks.join(' | '));
  // A tile looks the same from every game, and under a theme that belongs to none.
  assert.equal(new Set(seen.map((colours) => colours[0]).filter(Boolean)).size, 1);
  const own = seen[0][2];
  await page.evaluate(async () => { (await import('/src/lib/state/index.ts')).prefs.themeId = 'ocean'; });
  await page.keyboard.press('Control+1');
  await becomes(async () => (await tiles())[2].color, own);
  const stroke = (game) => page.evaluate((g) => { const e = Object.assign(document.createElement('i')); e.dataset.game = g; document.body.append(e); const s = getComputedStyle(e).getPropertyValue('--stroke'); e.remove(); return s; }, game);
  assert.deepEqual([await stroke('genshin'), await stroke('star_rail'), await stroke('zenless')], ['1px', '1px', '2px']);
});

check('tabs that hold more than a word say all of it, and no two share an id', { query: '?gallery' }, async (page) => {
  const strip = page.getByRole('tablist', { name: 'Pools' });
  const first = strip.getByRole('tab', { selected: true });
  await becomes(() => first.textContent().then((t) => /61.*Character Event Wish.*Guaranteed/.test(t)), true);
  await first.focus();
  await page.keyboard.press('ArrowRight');
  await becomes(() => strip.getByRole('tab', { selected: true }).textContent().then((t) => /Weapon Event Wish.*75\/25/.test(t)), true);
  assert.equal(await focused(page), 'gallery-pool-tab-weapon');
  assert.equal(await page.getByRole('tabpanel', { name: /Weapon Event Wish/ }).count(), 1);
  assert.deepEqual(await page.evaluate(() => [...document.querySelectorAll('[id]')].map((e) => e.id).filter((id, i, all) => all.indexOf(id) !== i)), []);
});

check('the pulls somebody saved are one number per account, typed, stepped or dragged', { query: '?gallery' }, async (page) => {
  const [inline, field] = [page.getByRole('spinbutton', { name: 'Pulls saved' }).nth(0), page.getByRole('spinbutton', { name: 'Pulls saved' }).nth(1)];
  const slider = page.getByRole('slider', { name: 'Pulls saved' });
  const saved = () => page.evaluate(() => JSON.parse(localStorage.getItem('wishtory.prefs.v1') ?? '{}').pullsToSpend);
  assert.equal(await field.inputValue(), '');
  await field.pressSequentially('1,2x0-');
  assert.deepEqual([await field.inputValue(), await inline.inputValue(), await slider.inputValue()], ['120', '120', '120']);
  await field.press('ArrowUp'); await field.press('PageUp'); await field.press('ArrowDown');
  await slider.press('ArrowRight');
  await becomes(saved, { 'genshin|812345678': 131 });
  await inline.fill('99999');
  assert.deepEqual([await field.inputValue(), await slider.inputValue()], ['9999', '180'], 'no more than fits, and the slider stops at its end');
  await inline.fill('');
  await becomes(saved, {});
  await inline.fill('62');
  await page.keyboard.press('Control+3');
  await becomes(() => page.getByRole('spinbutton', { name: 'Pulls saved' }).first().inputValue(), '');
  await page.keyboard.press('Control+1');
  await becomes(() => page.getByRole('spinbutton', { name: 'Pulls saved' }).first().inputValue(), '62');
});

check('what is not known about the next one says why when asked', { query: '?gallery' }, async (page) => {
  await page.evaluate(async () => (await import('/src/lib/state/index.ts')).session.pickAccount('700246813'));
  await page.getByRole('tab', { name: /Weapon Event Wish.*Not known yet/ }).click();
  await page.getByText('Not known yet if the next 5★ is guaranteed').waitFor();
  const why = page.getByRole('button', { name: 'Why?' }), answer = page.getByText(/^No 5★ is saved here yet/);
  assert.equal(await answer.isVisible(), false);
  await why.focus();
  await page.keyboard.press('Enter');
  assert.equal(await answer.isVisible(), true);
  assert.deepEqual(await misfits(page), []);
  await page.keyboard.press('Escape');
  await becomes(() => answer.isVisible(), false);
  assert.equal(await page.evaluate(() => document.activeElement.textContent), 'Why?');
});

for (const [width, room] of [[1600, 'beside'], [700, 'over']]) check(`details open ${room} their list and hand focus back, ${width} wide`, { width, query: '?gallery' }, async (page) => {
  const list = page.locator('.beside');
  const opener = page.getByRole('button', { name: 'Show details' });
  await opener.click();
  const details = page.getByRole('complementary', { name: 'Raiden Shogun' });
  await details.waitFor();
  assert.equal(await details.evaluate((e) => e === document.activeElement), true);
  assert.equal(await list.evaluate((e) => getComputedStyle(e).visibility), room === 'beside' ? 'visible' : 'hidden');
  const [a, b] = [await list.locator('dl').boundingBox(), await details.boundingBox()];
  if (room === 'beside') assert.ok(a.x + a.width <= b.x, 'neither lies on the other');
  await page.keyboard.press('Escape');
  await becomes(() => details.count(), 0);
  assert.equal(await opener.evaluate((e) => e === document.activeElement), true);
});

check('a passphrase can be looked at while it is typed', { query: '?gallery' }, async (page) => {
  const field = page.getByLabel('Passphrase');
  assert.equal(await field.getAttribute('type'), 'password');
  await page.getByRole('button', { name: 'Show what is typed' }).click();
  assert.deepEqual([await field.getAttribute('type'), await field.inputValue()], ['text', 'four words of mine']);
  await page.getByRole('button', { name: 'Hide what is typed' }).click();
  assert.equal(await field.getAttribute('type'), 'password');
});

check('a switch and the buttons of a message stand at the edge of their box', { width: 1920, height: 1080, query: '?gallery' }, async (page) => {
  const gaps = await page.evaluate(() => {
    const inner = (e) => e.getBoundingClientRect().right - parseFloat(getComputedStyle(e).paddingRight) - parseFloat(getComputedStyle(e).borderRightWidth);
    const right = (e) => e.getBoundingClientRect().right;
    return [
      ...[...document.querySelectorAll('.switch')].map((s) => inner(s.closest('.panel')) - right(s.querySelector('.track'))),
      // In a strip the buttons follow the words, and what opens the others stands at the edge.
      ...[...document.querySelectorAll('.notice:not(.strip) .actions, .notice.strip .end')].map((a) => right(a.closest('.content')) - right(a))
    ].map(Math.round);
  });
  assert.ok(gaps.length >= 5, String(gaps));
  assert.deepEqual(gaps.filter((g) => g !== 0), []);
});

check('the arrow of a select field stands inside its box, in the middle of its height', { query: '?gallery' }, async (page) => {
  await page.getByLabel('Theme').waitFor();
  const [box, sign] = await page.getByLabel('Theme').evaluate((e) => [e, e.parentElement.querySelector('svg')].map((x) => { const r = x.getBoundingClientRect(); return { top: r.top, bottom: r.bottom, right: r.right, height: r.height }; }));
  assert.ok(sign.top > box.top && sign.bottom < box.bottom && sign.right < box.right, JSON.stringify({ box, sign }));
  assert.ok(Math.abs((sign.top + sign.bottom) - (box.top + box.bottom)) <= 2, 'in the middle of its height');
});

check('tabs work with the keyboard', {}, async (page) => {
  await tab(page, 'Overview').focus();
  await page.keyboard.press('ArrowRight');
  await becomes(() => tab(page, 'History').getAttribute('aria-selected'), 'true');
  assert.equal(await focused(page), 'page-tab-history');
  await page.keyboard.press('End');
  await becomes(() => focused(page), 'page-tab-collection');
  await page.keyboard.press('ArrowRight');
  await becomes(() => focused(page), 'page-tab-overview');
  await becomes(() => tab(page, 'Overview').getAttribute('aria-selected'), 'true');
  assert.equal(await page.getByRole('tab', { selected: true }).count(), 1);
  assert.equal(await page.locator('[role=tab][tabindex="0"]').count(), 1);
  assert.equal(await page.locator('#page').getAttribute('aria-labelledby'), 'page-tab-overview');
});

check('the account menu works with the keyboard and gives focus back', {}, async (page) => {
  const button = page.getByRole('button', { name: /^Account:/ });
  await button.focus();
  await page.keyboard.press('Enter');
  await page.getByRole('menu').waitFor();
  await becomes(() => page.evaluate(() => document.activeElement.ariaChecked), 'true');
  await page.keyboard.press('ArrowDown');
  assert.match(await focused(page), /^Aether/);
  await page.keyboard.press('End');
  assert.match(await focused(page), /^Manage accounts/);
  await page.keyboard.press('ArrowDown');
  assert.match(await focused(page), /^Lumine/);
  await page.keyboard.press('i');
  assert.match(await focused(page), /^Import or export pulls/);
  await page.keyboard.press('Escape');
  assert.equal(await page.getByRole('menu').count(), 0);
  assert.match(await focused(page), /^Account:/);

  await page.keyboard.press('ArrowDown');
  await page.getByRole('menu').waitFor();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await becomes(async () => /Aether/.test(await button.textContent()), true);
  assert.match(await focused(page), /^Account:/);

  await button.click();
  await page.getByRole('menu').waitFor();
  await page.mouse.click(700, 500);
  assert.equal(await page.getByRole('menu').count(), 0);
  await button.click();
  await button.click();
  assert.equal(await page.getByRole('menu').count(), 0);

  await button.click();
  await page.getByRole('menuitem', { name: 'Use a history link' }).click();
  await page.getByRole('dialog').waitFor();
  await page.keyboard.press('Escape');
  assert.equal(await page.getByRole('dialog').count(), 0);
  assert.match(await focused(page), /^Account:/);
});

check('a menu goes when what it belongs to does, and focus stays with its button', { query: '?gallery', height: 700 }, async (page) => {
  const menu = page.getByRole('menu');
  const button = page.getByRole('button', { name: /^Account:/ });
  await button.click();
  await menu.waitFor();
  await page.keyboard.press('Control+2');
  await menu.waitFor({ state: 'detached' });
  await becomes(() => heading(page).textContent(), 'Honkai: Star Rail');
  await becomes(() => button.evaluate((e) => document.activeElement === e), true);

  const example = page.locator('#menu-button');
  await example.click();
  await menu.waitFor();
  await page.locator('#page').evaluate((e) => { e.scrollTop += 60; });
  await menu.waitFor({ state: 'detached' });
  await becomes(() => example.evaluate((e) => document.activeElement === e), true);
  assert.equal(await page.locator('#page').evaluate((e) => e.scrollTop), 60, 'handing focus back does not scroll the page back');
});

check('a menu keeps its signs on the line of their words, and what is counted at the edge', {}, async (page) => {
  await page.getByRole('button', { name: /^Account:/ }).click();
  await page.getByRole('menuitemradio', { name: 'Lumine 1,200 pulls 812345678, UTC+8', exact: true }).waitFor();
  const rows = await page.getByRole('menu').locator('button').evaluateAll((all) => all.map((b) => {
    const middle = (e) => { const r = e.getBoundingClientRect(); return (r.top + r.bottom) / 2; };
    const words = document.createRange();
    words.selectNodeContents([...b.children].find((e) => !e.querySelector('svg') && e.textContent.trim()));
    const value = [...b.children].find((e) => /^[\d,]+ pulls?$/.test(e.textContent));
    return { off: b.querySelector('svg') ? Math.abs(middle(b.querySelector('svg')) - middle(words)) : 0, right: value ? Math.round(value.getBoundingClientRect().right) : null };
  }));
  for (const { off } of rows) assert.ok(off <= 1, `a sign stands ${off} px beside its line`);
  const edges = rows.map((r) => r.right).filter((r) => r !== null);
  assert.equal(edges.length, 2);
  assert.equal(edges[0], edges[1], 'the counts end on one line');
});

check('whatever opens a list says so with the same sign, after its words', { query: '?gallery' }, async (page) => {
  const seen = await page.evaluate(() => {
    const of = (e, end) => { const sign = e.querySelector('svg:last-of-type'); return { path: sign?.querySelector('path').getAttribute('d'), after: sign ? sign.getBoundingClientRect().left >= end : null }; };
    const end = (e) => { const r = document.createRange(); r.selectNodeContents([...e.childNodes].findLast((n) => n.textContent.trim())); return r.getBoundingClientRect().right; };
    const buttons = [...document.querySelectorAll('[aria-haspopup=menu]')].map((e) => of(e, end(e)));
    const selects = [...document.querySelectorAll('#page select')].map((e) => ({ ...of(e.parentElement, e.getBoundingClientRect().left), drawn: getComputedStyle(e).backgroundImage }));
    return { buttons, selects };
  });
  assert.ok(seen.buttons.length >= 2 && seen.selects.length >= 1);
  assert.equal(new Set([...seen.buttons, ...seen.selects].map((s) => s.path)).size, 1);
  assert.ok([...seen.buttons, ...seen.selects].every((s) => s.after));
  assert.ok(seen.selects.every((s) => s.drawn === 'none'));
});

check('two accounts with the same nickname', {
  mock: () => { window.__wishtoryMock = { list_accounts: async (_, real) => (await real()).map((a) => ({ ...a, nickname: 'Same' })) }; }
}, async (page) => {
  await page.getByRole('button', { name: /^Account:/ }).click();
  assert.equal(await page.getByRole('menuitemradio', { name: /^Same/ }).count(), 2);
});

check('a dialog keeps focus inside, closes in every way, and gives focus back', { query: '?gallery' }, async (page) => {
  const button = page.locator('#dialog-button'), dialog = page.getByRole('alertdialog');
  const open = async () => { await button.focus(); await page.keyboard.press('Enter'); await dialog.waitFor(); };
  const closed = async () => { await becomes(() => dialog.count(), 0); assert.equal(await focused(page), 'dialog-button'); };
  await open();
  for (let i = 0; i < 8; i++) {
    await page.keyboard.press('Tab');
    assert.ok(await page.evaluate(() => document.activeElement === document.body || !!document.activeElement.closest('dialog')), 'focus stays inside');
  }
  await page.keyboard.press('Escape');
  await closed();
  await open();
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  await closed();
  await open();
  await page.mouse.click(20, 400);
  await closed();
  await open();
  await dialog.getByRole('button', { name: 'Delete 1,200 pulls' }).click();
  await closed();
  // `onclose` ran once each time: after Escape, the cross, a click outside and a button that only set `open` to false.
  await becomes(() => page.locator('[data-closed]').getAttribute('data-closed'), '4');

  await open(); // what was typed is not lost by a click beside the dialog
  await dialog.getByRole('switch').press('Space');
  await dialog.getByRole('switch').press('Space');
  await page.mouse.click(20, 400);
  assert.equal(await dialog.count(), 1);
  await page.keyboard.press('Escape');
  await closed();

  await open();
  assert.equal(await focused(page), 'Keep them', 'a question starts on the safe answer');
  // a press that starts inside and ends outside is a selection, not a click outside
  const box = await dialog.boundingBox();
  await page.mouse.move(box.x + 60, box.y + 90);
  await page.mouse.down();
  await page.mouse.move(box.x - 60, box.y + 90);
  await page.mouse.up();
  assert.equal(await dialog.count(), 1);

  await page.evaluate(async () => { // closed and opened again in one moment: the first one's late event must not close the second
    document.querySelector('dialog button[aria-label="Close"]').click();
    await Promise.resolve();
    document.querySelector('#dialog-button').click();
  });
  await page.waitForTimeout(200);
  assert.equal(await dialog.count(), 1);

  await dialog.getByRole('switch', { name: 'Cannot be closed right now' }).press('Space');
  for (let i = 0; i < 3; i++) await page.keyboard.press('Escape');
  await page.waitForTimeout(100);
  assert.equal(await dialog.count(), 1);
  assert.ok(await dialog.evaluate((e) => e.matches(':modal')));
  await dialog.getByRole('switch', { name: 'Cannot be closed right now' }).press('Space');

  await page.keyboard.press('Control+2'); // the page under a dialog stays as it is
  assert.equal(await heading(page).textContent(), 'Genshin Impact');
  await page.keyboard.press('Escape');
  await closed();
});

check('every icon button says its name and shortcut in a tooltip', {}, async (page) => {
  const tooltip = page.getByRole('tooltip');
  for (const [name, text] of [['Genshin Impact', 'Genshin ImpactCtrl+1'], ['Zenless Zone Zero', 'Zenless Zone ZeroCtrl+3'], ['Open settings. A catalog update is waiting for your review. Wishtory 0.9.0 is available', 'Open settings. A catalog update is waiting for your review. Wishtory 0.9.0 is availableCtrl+,'], ['Refresh', 'Read new pulls from GenshinCtrl+R']]) {
    const button = page.getByRole('button', { name, exact: true });
    await button.hover();
    await becomes(async () => (await tooltip.count()) && (await tooltip.innerText()).trim(), text);
    const [at, owner] = [await tooltip.boundingBox(), await button.boundingBox()];
    assert.ok(at.x >= 0 && at.y >= 0 && at.x + at.width <= 1360 && (at.x >= owner.x + owner.width || at.y >= owner.y + owner.height), 'beside the button and inside the window');
  }
  await tooltip.hover(); // it can be reached and read with the pointer
  await page.waitForTimeout(250);
  assert.equal(await tooltip.count(), 1);
  await page.mouse.move(600, 500);
  await becomes(() => tooltip.count(), 0);

  await page.keyboard.press('Tab');
  await becomes(() => tooltip.innerText(), 'Genshin ImpactCtrl+1');
  await page.keyboard.press('Tab');
  await becomes(() => tooltip.innerText(), 'Honkai: Star RailCtrl+2');
  await page.keyboard.press('Escape');
  await becomes(() => tooltip.count(), 0);
  assert.equal(await focused(page), 'Honkai: Star Rail');
  await page.keyboard.press('Shift+Tab');
  await becomes(() => tooltip.count(), 1);
  await page.keyboard.press('Enter');
  await becomes(() => tooltip.count(), 0);
  assert.equal(await page.locator('[title]').count(), 0);
});

/** The longest name an account can have, on every account. */
const LONG = 'Wise and Belle of the Random Play shop 40';
const longNames = `window.__wishtoryMock = { list_accounts: async (_, real) => (await real()).map((a) => ({ ...a, nickname: '${LONG}' })) };`;

/** A check that goes through every size by itself, in as many windows, and returns a list of what is wrong. */
const checkSizes = (name, options) => later(name, 3, async () => {
  const wrong = await atEverySize(app.url, options);
  if (wrong.length) throw new Error(wrong.join('\n'));
});
/** Goes through what `steps` do and looks after each one. Whatever does not fit fails the window it happened in. */
const looking = (steps) => async (page) => {
  for (const [what, step] of Object.entries(steps)) {
    await step(page);
    await page.waitForTimeout(150);
    assert.deepEqual(await misfits(page), [], `${what} at ${JSON.stringify(page.viewportSize())}`);
  }
};
const press = (key) => (page) => page.keyboard.press(key);

checkSizes('every page, game and dialog fits every window, with the longest account name and a notice', {
  init: longNames, query: '?upgraded=1234',
  act: looking({
    'Star Rail': press('Control+2'), Zenless: press('Control+3'), Settings: press('Control+,'), About: press('F1'),
    Import: async (page) => { await tab(page, 'Import and export').click(); }, Genshin: press('Control+1'),
    'the account menu': async (page) => { await page.getByRole('button', { name: /^Account:/ }).click(); await page.getByRole('menu').waitFor(); },
    'the link dialog': async (page) => { await page.getByRole('menuitem', { name: 'Use a history link' }).click(); await page.getByRole('dialog').waitFor(); },
    'a finished refresh': async (page) => { await page.keyboard.press('Escape'); await page.keyboard.press('Control+r'); await page.getByText('10 new pulls saved.').waitFor(); }
  })
});
checkSizes('every part of the kit fits every window, with dialogs and messages', {
  query: '?gallery',
  act: looking({
    'Star Rail': press('Control+2'), Zenless: press('Control+3'), Genshin: press('Control+1'),
    details: async (page) => { await page.getByRole('button', { name: 'Show details' }).click(); await page.getByRole('complementary').waitFor(); },
    messages: async (page) => { for (const name of ['Show a success', 'Show a note', 'Show an error']) await page.getByRole('button', { name }).click(); },
    'a long dialog': async (page) => { await page.getByRole('button', { name: 'Open a long dialog' }).click(); await page.getByRole('button', { name: 'Close it' }).hover(); }
  })
});

// 640 by 480 is the smallest window; these are it, and a small laptop's, zoomed in as far as WCAG asks for.
checkSizes('a window that was zoomed in shows everything', {
  sizes: [[490, 320], [320, 240]], init: longNames, query: '?upgraded=1234',
  act: looking({
    Zenless: press('Control+3'), Settings: press('Control+,'), Genshin: press('Control+1'),
    'the end of the page': async (page) => { await page.locator('main').evaluate((e) => { e.scrollTop = e.scrollHeight; }); assert.ok((await page.locator('#page').boundingBox()).height >= 200); }
  })
});

check('a page has exactly the height that is left, whatever stands above it', { query: '?slow=1', width: 960, height: 504 }, async (page) => {
  await page.locator('#page').evaluate((e) => { e.innerHTML = '<div id="full" style="height:100%"></div>'; });
  const left = () => page.evaluate(() => {
    const area = document.querySelector('#page'), full = document.querySelector('#full').getBoundingClientRect(), style = getComputedStyle(area);
    return { scrolls: area.scrollHeight > area.clientHeight, gap: Math.round(innerHeight - full.bottom - parseFloat(style.paddingBottom)), height: Math.round(full.height) };
  });
  const before = await left();
  assert.deepEqual([before.scrolls, before.gap], [false, 0]);
  await page.keyboard.press('Control+r');
  await page.getByText(/Reading/).waitFor();
  const during = await left();
  assert.deepEqual([during.scrolls, during.gap], [false, 0]);
  assert.ok(during.height < before.height - 40, 'the strip takes its room from the page');
});

check('everything grows with the window, and a list keeps its place while it does', { query: '?gallery', width: 1920, height: 1080 }, async (page) => {
  const size = () => page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));
  const button = async () => (await page.getByRole('button', { name: 'Refresh', exact: true }).first().boundingBox()).height;
  for (const [width, height, px] of [[640, 480, 16], [1080, 1920, 16], [2560, 1080, 16], [2560, 1440, 19.2], [5120, 1440, 19.2], [3840, 2160, 25.6], [7680, 4320, 25.6], [1920, 1080, 16]]) {
    await page.setViewportSize({ width, height });
    await becomes(async () => Math.round((await size()) * 10) / 10, px);
    await becomes(async () => Math.abs((await button()) - 2.75 * px) < 0.6, true);
  }
  const list = page.getByRole('list', { name: 'Example rows' });
  /** The row at the top edge, and how much of it is above the edge, as a share of its height. */
  const place = () => list.evaluate(async (box) => {
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))); // what is there after the next frame
    const edge = box.getBoundingClientRect().top;
    for (const row of box.querySelectorAll('[role=listitem]')) {
      const r = row.getBoundingClientRect();
      if (r.bottom > edge + 0.5) return [row.textContent.trim(), (edge - r.top) / r.height];
    }
  });
  await list.evaluate((box) => { box.scrollTop = 1_234_567; });
  await page.waitForTimeout(100);
  const [row, share] = await place();
  for (let i = 0; i <= 40; i++) { // dragged to a 4K screen and back, in small steps
    const k = 1 + (i <= 20 ? i : 40 - i) / 20;
    await page.setViewportSize({ width: Math.round(1920 * k), height: Math.round(1080 * k) });
    const now = await place();
    assert.equal(now?.[0], row, `step ${i}`);
    assert.ok(Math.abs(now[1] - share) < 0.06, `step ${i}: ${now[1]} instead of ${share}`);
  }
  await list.evaluate((box) => { box.scrollTop = box.scrollHeight; }); // from the end the browser would cut the place short
  await page.waitForTimeout(100);
  await page.setViewportSize({ width: 3840, height: 2160 });
  await list.getByText('Row 49,999', { exact: true }).waitFor();
  await page.setViewportSize({ width: 1920, height: 1080 });
  await page.waitForTimeout(100);
  await list.getByText('Row 49,999', { exact: true }).waitFor();
});

check('a page of a game shows the name of the account and never its UID', {
  mock: () => { window.__wishtoryMock = { list_accounts: async (_, real) => (await real()).map((a, i) => ({ ...a, nickname: i ? null : a.nickname })) }; }
}, async (page) => {
  const uids = await page.evaluate(async () => (await import('/src/lib/state/index.ts')).library.accounts.map((a) => a.uid));
  assert.ok(uids.length > 3);
  const shown = async () => { const text = await page.locator('body').innerText(); return uids.filter((uid) => text.includes(uid)); };
  for (const key of ['Control+1', 'Control+2', 'Control+3']) {
    await page.keyboard.press(key);
    await page.waitForTimeout(400);
    assert.deepEqual(await shown(), []);
  }
  await page.keyboard.press('Control+1');
  const button = page.getByRole('button', { name: /^Account:/ });
  await button.click();
  await page.getByRole('menuitemradio', { name: /^Account 2/ }).click();
  await becomes(async () => (await button.innerText()).replace(/\s+/g, ' ').trim(), 'Account: Account 2');
  await button.click();
  assert.equal((await shown()).length, 2);
});

check('the shortcuts', {}, async (page) => {
  await page.keyboard.press('Control+3');
  await becomes(() => heading(page).textContent(), 'Zenless Zone Zero');
  await page.keyboard.press('Alt+1');
  await becomes(() => heading(page).textContent(), 'Genshin Impact');
  await page.keyboard.press('Control+f');
  await becomes(() => tab(page, 'History').getAttribute('aria-selected'), 'true');
  await page.keyboard.press('Control+,');
  await becomes(() => tab(page, 'Settings').getAttribute('aria-selected'), 'true');
  await page.keyboard.press('F1');
  await becomes(() => tab(page, 'About').getAttribute('aria-selected'), 'true');
  await page.keyboard.press('Control+1');
  await page.keyboard.press('Control+r');
  await page.getByText('10 new pulls saved.').waitFor();
  assert.equal(await page.evaluate(() => window.__wishtoryCalls.filter((c) => c.cmd === 'refresh_from_game').length), 1);
});

check('a refresh can be stopped, and names its own game', { query: '?slow=1' }, async (page) => {
  await page.getByRole('button', { name: 'Refresh', exact: true }).click();
  await page.keyboard.press('Control+2');
  await page.getByText(/^Genshin: Reading/).waitFor();
  await page.getByRole('button', { name: 'Stop refresh' }).click();
  await page.getByText(/^Genshin: Refresh stopped/).waitFor({ timeout: 5000 });
  assert.equal(await page.getByRole('button', { name: 'Refresh', exact: true }).count(), 1);
});

check('a failed refresh says what to do next', {
  mock: () => { window.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'failed', error: { code: 'auth_expired', message: 'The history link has expired.' } }) }; }
}, async (page) => {
  await page.keyboard.press('Control+r');
  await message(page, 'In Genshin, open Wish, then History, let the list load, then refresh again.').waitFor();
  await page.keyboard.press('Control+2'); // the way out is for the game that failed, not for the one that is open now
  await becomes(() => heading(page).textContent(), 'Honkai: Star Rail');
  await page.getByRole('button', { name: 'Use a history link' }).click();
  await page.getByRole('dialog').getByText(/Genshin/).first().waitFor();
  await page.getByRole('dialog').getByRole('textbox').fill('https://example.com/log?authkey=1');
  await page.keyboard.press('Enter');
  await becomes(() => page.evaluate(() => window.__wishtoryCalls.find((c) => c.cmd === 'fetch_history')?.args.game), 'genshin');
  await becomes(() => page.evaluate(() => document.activeElement.id), 'page'); // the button that opened the dialog went with its message
});

check('the link a person pastes does not stay in the window', { query: '?slow=1' }, async (page) => {
  const open = async () => {
    await page.getByRole('button', { name: /^Account:/ }).click();
    await page.getByRole('menuitem', { name: 'Use a history link' }).click();
  };
  await open();
  const field = page.getByRole('textbox', { name: 'Address' });
  await field.fill('example.com');
  assert.equal(await page.getByRole('alert').count(), 0);
  await page.keyboard.press('Tab');
  await page.getByRole('alert').getByText('This does not begin with https://. Paste the whole address.').waitFor();
  await field.fill('');
  await page.getByRole('button', { name: 'Read pulls' }).click();
  await page.getByRole('alert').getByText('Paste the address first.').waitFor();
  await becomes(() => field.evaluate((e) => document.activeElement === e), true);
  await field.fill('https://example.com/log?authkey=SECRET');
  assert.equal(await page.getByRole('alert').count(), 0);
  await page.getByRole('button', { name: 'Read pulls' }).click();
  await page.getByText(/Reading/).waitFor();
  assert.ok(!(await page.content()).includes('SECRET'));
  assert.ok(!(await page.evaluate(() => JSON.stringify(localStorage))).includes('SECRET'));
  await page.getByText('10 new pulls saved.').waitFor({ timeout: 8000 });
  await open();
  assert.equal(await page.getByRole('textbox', { name: 'Address' }).inputValue(), '');
});

check('scroll comes back where it was left', { query: '?gallery', height: 700 }, async (page) => {
  await page.locator('#page').evaluate((e) => { e.scrollTop = 400; });
  await page.waitForTimeout(50);
  await page.keyboard.press('Control+2');
  await becomes(() => page.locator('#page').evaluate((e) => e.scrollTop), 0);
  await page.keyboard.press('Control+1');
  await becomes(() => page.locator('#page').evaluate((e) => e.scrollTop), 400);
});

// What a page does whose figures come after it: the box is there first, and what it scrolls arrives later.
check('scroll comes back also when the content arrives after its page', {}, async (page) => {
  await page.evaluate(async () => {
    const { rememberScroll } = await import('/src/lib/state/scroll.ts');
    window.open_ = (height) => {
      document.querySelector('#box')?.remove();
      window.leave?.();
      document.body.insertAdjacentHTML('beforeend', '<div id="box" style="position:fixed;inset:0 auto auto 0;z-index:9;width:200px;height:100px;overflow:auto"></div>');
      const box = document.querySelector('#box');
      if (height) grow(height);
      window.leave = rememberScroll('late')(box);
    };
    window.grow = (height) => { document.querySelector('#box').innerHTML = `<div style="height:${height}px"></div>`; };
  });
  const at = () => page.locator('#box').evaluate((e) => e.scrollTop);
  const frames = () => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  await page.evaluate(() => { open_(900); document.querySelector('#box').scrollTop = 500; });
  await frames();
  await page.evaluate(() => open_(0));
  assert.equal(await at(), 0);
  await page.evaluate(() => grow(300)); // the first part of it
  await becomes(at, 200);
  await page.evaluate(() => grow(900));
  await becomes(at, 500);

  await page.evaluate(() => open_(300));
  await frames();
  assert.equal(await at(), 200);
  await page.evaluate(() => open_(900));
  assert.equal(await at(), 500, 'a page that never became long enough forgets nothing');

  await page.evaluate(() => open_(300));
  await frames();
  await page.locator('#box').hover();
  await page.mouse.wheel(0, -120);
  await becomes(at, 80);
  await page.evaluate(() => grow(900));
  await frames();
  assert.equal(await at(), 80, 'somebody who has begun to scroll is left alone');
});

check('a list of 50,000 rows draws only what is seen', { query: '?gallery' }, async (page) => {
  const list = page.getByRole('list', { name: 'Example rows' });
  assert.ok((await list.getByRole('listitem').count()) < 40);
  await page.getByRole('button', { name: 'Go to row 40,000' }).click();
  await list.getByText('Row 40,001', { exact: true }).waitFor();
  await list.evaluate((e) => { e.scrollTop = e.scrollHeight; });
  await list.getByText('Row 49,999', { exact: true }).waitFor();
  assert.ok((await list.getByRole('listitem').count()) < 40);
});

check('pictures stay after the catalog is loaded again', { query: '?gallery' }, async (page) => {
  // The harness blocks the picture servers, so this one answers itself.
  await page.unroute(/enka\.network|githubusercontent/);
  await page.route(/enka\.network|githubusercontent/, (r) => r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>' }));
  await page.reload();
  await page.getByRole('heading', { name: 'Items' }).scrollIntoViewIfNeeded(); // pictures far below wait until somebody comes near
  const shown = () => page.evaluate(() => [...document.querySelectorAll('[aria-label="Unknown item"]')].length + [...document.querySelectorAll('.icon img')].filter((i) => getComputedStyle(i).opacity === '1').length);
  await becomes(async () => (await shown()) > 10, true);
  await page.evaluate(async () => {
    const { catalog } = await import('/src/lib/state/index.ts');
    const before = catalog.items;
    await catalog.reload(); // what happens after a catalog update was applied
    if (catalog.items === before) throw new Error('the catalog was not loaded again');
  });
  await page.waitForTimeout(300);
  assert.ok((await shown()) > 10);
});

check('the first start and a start that fails', { query: '?accounts=0' }, async (page) => {
  await page.getByText('No account yet').waitFor();
  await page.addInitScript(() => { window.__wishtoryMock = { startup_error: () => ({ code: 'database', message: 'The data folder cannot be opened.' }) }; });
  await page.reload();
  await page.getByRole('heading', { name: 'Wishtory could not start' }).waitFor();
  await page.getByText('The data folder cannot be opened.').waitFor();
  await page.waitForFunction(() => window.__wishtoryCalls?.some((c) => c.cmd === 'window_ready'));
  const { top, bottom } = await page.locator('main > *').evaluate((e) => { const r = e.getBoundingClientRect(); return { top: r.top, bottom: innerHeight - r.bottom }; });
  assert.ok(Math.abs(top - bottom) <= 2, `in the middle of the window, not ${top} above and ${bottom} below`);
});

check('the hidden window is shown once, in the colour of its page, with the page in it or its outline', { prefs: { mode: 'light' } }, async (page) => {
  await becomes(() => calls(page, 'window_ready'), 1);
  const { order, sent, bg } = await page.evaluate(() => ({
    order: window.__wishtoryCalls.map((c) => c.cmd), sent: window.__wishtoryCalls.find((c) => c.cmd === 'window_ready').args,
    bg: getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()
  }));
  assert.ok(order.indexOf('window_ready') > order.indexOf('list_accounts'));
  assert.deepEqual(sent, { background: bg });
  assert.match(bg, /^#[0-9a-f]{6}$/);
  await page.goto(`${app.url}/?slow=1`); // the answers take longer than anyone should look at nothing
  await page.waitForFunction(() => window.__wishtoryCalls?.some((c) => c.cmd === 'window_ready'));
  assert.equal(await page.locator('#page').getAttribute('aria-busy'), 'true');
  await page.locator('#page[aria-busy=false]').waitFor();
  await page.waitForTimeout(150);
  assert.equal(await calls(page, 'window_ready'), 1);
});

check('while the first answers are on their way, a page shows its own outline, and it fits', { width: 960, height: 504 }, async (page) => {
  await page.addInitScript(() => { window.__wishtoryMock = { list_accounts: () => new Promise(() => {}) }; });
  const outlines = [];
  for (const name of ['overview', 'history', 'insights', 'collection', 'transfer', 'settings']) {
    await page.evaluate((name) => localStorage.setItem('wishtory.page', name), name);
    await page.reload();
    await page.locator('#page .skeleton').first().waitFor();
    for (const [width, height] of [[640, 480], [1920, 1080]]) {
      await page.setViewportSize({ width, height });
      assert.deepEqual(await misfits(page, { oneScreen: true }), [], `${name} at ${width}x${height}`);
    }
    outlines.push(await page.locator('#page .skeleton').evaluateAll((all) => all.map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round).join(); }).join(' ')));
  }
  assert.equal(new Set(outlines.slice(0, 5)).size, 5, 'none looks like another');
  assert.equal(outlines[4], outlines[5], 'the pages of the app are alike');
});

check('a window that had no size at the start is laid out by its first one', { query: '?gallery', width: 1, height: 1 }, async (page) => {
  await page.waitForFunction(() => window.__wishtoryCalls?.some((c) => c.cmd === 'window_ready'));
  for (const [width, height, root] of [[3840, 2160, '25.6px'], [640, 480, '16px']]) {
    await page.setViewportSize({ width, height });
    await becomes(() => page.evaluate(() => getComputedStyle(document.documentElement).fontSize), root);
    await page.getByRole('list', { name: 'Example rows' }).scrollIntoViewIfNeeded();
    await becomes(async () => (await page.getByRole('list', { name: 'Example rows' }).getByRole('listitem').count()) > 5, true);
    assert.deepEqual(await misfits(page), []);
  }
});

/** A message above the page or in the corner, by what it says. */
const message = (page, text) => page.getByRole('group').filter({ hasText: text });
/** Three things to say at once: figures that cannot be read, a refresh that failed, and what an upgrade did. */
const troubled = {
  query: '?upgraded=120', mock: () => { window.__wishtoryMock = {
    refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'failed', error: { code: 'auth_expired', message: 'The sign-in in the history link has ended.' } }),
    get_pity: () => { throw { code: 'database', message: 'The history file is damaged.' }; }
  }; }
};
const pageTop = (page) => page.locator('#page').evaluate((e) => e.getBoundingClientRect().top);

check('one message stands above the page, the most urgent one, and the others wait behind it', {
  width: 1920, height: 1080, query: '?upgraded=120',
  mock: () => { window.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'failed', error: { code: 'auth_expired', message: 'The sign-in in the history link has ended.' } }) }; }
}, async (page) => {

  await message(page, '120 pulls had been saved twice').waitFor();
  assert.equal(await page.getByRole('button', { name: /more/ }).count(), 0);
  await page.keyboard.press('Control+r');
  await message(page, 'Genshin could not be refreshed').waitFor();
  assert.ok((await message(page, 'Genshin could not be refreshed').boundingBox()).height <= 57, 'one line high, with what to do about it');
  await page.evaluate(async () => {
    window.__wishtoryMock.get_pity = () => { throw { code: 'database', message: 'The history file is damaged.' }; };
    await (await import('/src/lib/state/index.ts')).library.reload();
  });
  const first = message(page, 'What you see is from before the last change');
  await first.waitFor();
  assert.equal(await page.getByRole('group').count(), 1);
  assert.ok((await first.boundingBox()).height <= 57, 'one line high');
  const before = await pageTop(page);

  const more = page.getByRole('button', { name: '2 more messages' });
  await more.click();
  const others = page.locator('#more-messages');
  assert.deepEqual(await others.getByRole('group').locator('b').allInnerTexts(), ['Genshin could not be refreshed.', '120 pulls had been saved twice.']);
  assert.equal(await pageTop(page), before, 'the page stays where it is');
  const [over, under] = [await others.boundingBox(), await first.boundingBox()];
  assert.ok(Math.abs(over.x - under.x) < 1 && Math.abs(over.width - under.width) < 1 && over.y >= under.y + under.height, 'below the first and as wide');
  await page.keyboard.press('Escape');
  await others.waitFor({ state: 'hidden' });
  assert.equal(await more.evaluate((e) => document.activeElement === e), true);
});

check('a refresh ends with a short message and leaves the page where it was', {}, async (page) => {
  const before = await pageTop(page);
  await page.keyboard.press('Control+r');
  await page.getByText('10 new pulls saved.').waitFor();
  await becomes(() => pageTop(page), before);
  assert.equal(await page.locator('main').getByRole('group').count(), 0);
});

check('focus goes on when a message is closed: to the next one, then to the page', troubled, async (page) => {
  await page.keyboard.press('Control+r');
  await page.getByRole('button', { name: '2 more messages' }).focus();
  await page.keyboard.press('Enter');
  const others = page.locator('#more-messages');
  const now = () => page.evaluate(() => { const e = document.activeElement; return e.id || e.querySelector('b')?.textContent || e.textContent.trim(); });
  await others.getByRole('group').nth(0).getByRole('button', { name: 'Close this message' }).focus();
  await page.keyboard.press('Enter');
  await becomes(now, '120 pulls had been saved twice.');
  await page.keyboard.press('Enter'); // a key that is still held closes nothing that was not read
  assert.equal(await others.getByRole('group').count(), 1);
  await others.getByRole('button', { name: 'Close this message' }).focus();
  await page.keyboard.press('Enter');
  await becomes(now, 'This account’s history could not be loaded.');
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await page.getByRole('button', { name: 'Try again' }).focus();
  await page.keyboard.press('Enter');
  await becomes(now, 'page');

  await page.evaluate(async () => { const { toasts } = await import('/src/lib/state/index.ts'); toasts.error('First'); toasts.error('Second'); });
  await message(page, 'First').getByRole('button', { name: 'Close this message' }).focus();
  await page.keyboard.press('Enter');
  await becomes(now, 'Second');
  await message(page, 'Second').getByRole('button', { name: 'Close this message' }).focus();
  await page.keyboard.press('Enter');
  await becomes(now, 'page');
});

check('a message is read out once: by the place it appears in, or by itself where that says nothing', { ...troubled, query: '?gallery&upgraded=120' }, async (page) => {
  await page.keyboard.press('Control+r');
  await message(page, 'could not be').first().waitFor();
  await page.getByRole('button', { name: 'Show an error' }).click();
  const nested = () => page.evaluate(() => {
    const live = (e) => (e.getAttribute('aria-live') ?? 'off') !== 'off' || ['alert', 'status', 'log'].includes(e.getAttribute('role'));
    return [...document.querySelectorAll('*')].filter((e) => live(e) && e.parentElement?.closest('[aria-live]:not([aria-live=off]), [role=alert], [role=status], [role=log]')).map((e) => e.outerHTML.slice(0, 120));
  });
  assert.deepEqual(await nested(), []);
  assert.equal(await page.locator('#page').getByRole('status').filter({ hasText: '10 new pulls saved.' }).count(), 1, 'one on a page speaks for itself');
  assert.equal(await page.locator('#page').getByRole('alert').filter({ hasText: 'Genshin could not be refreshed' }).count(), 1);
});

checkSizes('messages leave room for the page, and stand on its edges, in every window', {
  ...troubled, init: troubled.mock,
  act: async (page, size) => {
    await page.keyboard.press('Control+r');
    await page.getByRole('button', { name: '2 more messages' }).waitFor();
    const at = await page.evaluate(() => {
      const box = (e) => e.getBoundingClientRect(), strip = box(document.querySelector('main [role=group]')), main = document.querySelector('main');
      return { scrolls: main.scrollHeight > main.clientHeight, left: strip.left - box(document.querySelector('h1')).left, right: strip.right - box([...document.querySelectorAll('header button')].at(-1)).right, height: strip.height };
    });
    assert.deepEqual([at.scrolls, Math.round(at.left), Math.round(at.right)], [false, 0, 0], `${size}`);
    await page.getByRole('button', { name: '2 more messages' }).click();
    assert.deepEqual(await misfits(page), [], `the others at ${size}`);
  }
});

check('what an upgrade did is told once and has no way back', { query: '?upgraded=120' }, async (page) => {
  const notice = message(page, '120 pulls had been saved twice');
  await notice.waitFor();
  assert.match(await notice.innerText(), /The doubles are gone.*from before is kept as a file/s);
  assert.deepEqual(await notice.getByRole('button').evaluateAll((all) => all.map((b) => b.ariaLabel ?? b.textContent.trim())), ['Show the file', 'Close this message']);
  await page.keyboard.press('Control+,'); // it stands above every page
  await notice.getByRole('button', { name: 'Show the file' }).click();
  await becomes(() => calls(page, 'open_safety_folder'), 1);
  await page.evaluate(() => { window.__wishtoryMock = { dismiss_upgrade_notice: () => { throw { code: 'database', message: 'The history could not be written.' }; } }; });
  await notice.getByRole('button', { name: 'Close this message' }).click();
  await page.getByText('The history could not be written.').waitFor();
  assert.equal(await notice.count(), 1, 'it stays until that is saved');
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await notice.getByRole('button', { name: 'Close this message' }).click();
  await becomes(() => notice.count(), 0);
  assert.equal(await calls(page, 'dismiss_upgrade_notice'), 2);
});

check('a number that is a minimum says so, and a plan says what it counts on', { query: '?gallery&pulls=220' }, async (page) => {
  await page.evaluate(async () => (await import('/src/lib/state/index.ts')).session.pickAccount('700246813'));
  const face = page.getByRole('img', { name: /, at least \d+ pulls/ });
  await face.waitFor();
  assert.match(await face.innerText(), /\d+\+$/);
  await page.getByRole('tab', { name: /Weapon Event Wish/ }).click();
  await page.getByRole('button', { name: 'What does this count on?' }).click();
  await page.getByText(/may take fewer\. It is not known whether your next 5★ is guaranteed.*Epitomized Path/).waitFor();
  assert.deepEqual(await misfits(page), []);
});

check('a refresh tells about doubles it removed', { query: '?repeats=12' }, async (page) => {
  await page.getByRole('button', { name: 'Refresh' }).click();
  await message(page, '12 pulls from a file had been saved twice').waitFor();
  await page.getByText('10 new pulls saved.').waitFor();
});

check('nobody is kept from their history by banners that cannot be read', {
  query: '?gallery', mock: () => { window.__wishtoryMock = { get_banners: () => { throw { code: 'other', message: 'The banner list is damaged.' }; }, get_catalog_status: () => { throw { code: 'other', message: 'No status.' }; } }; }
}, async (page) => {
  const alert = message(page, 'The game catalog could not be loaded');
  await alert.waitFor();
  await page.locator('[data-pity]').waitFor();
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await alert.getByRole('button', { name: 'Try again' }).click();
  await becomes(() => alert.count(), 0);
  await page.getByText(/ left$/).first().waitFor();
});

check('a history that cannot be read says so, and can be tried again', {
  query: '?gallery', mock: () => { window.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The history file is damaged.' }; } }; }
}, async (page) => {
  await message(page, 'The history file is damaged.').waitFor();
  await page.getByRole('button', { name: 'Copy error details' }).first().click();
  await page.getByText('Error details copied.').waitFor();
  assert.match(await page.evaluate(() => navigator.clipboard.readText()), /^Wishtory .*\nPage: overview, genshin\nError: database\nThe history file is damaged\.$/);
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await page.getByRole('button', { name: 'Try again' }).click();
  await page.locator('[data-pity]').waitFor();
  assert.equal(await page.getByText('The history file is damaged.').count(), 0);
  // New pulls were saved but cannot be read: the old figures stay, and say that they are old.
  await page.evaluate(() => { window.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The history file is busy.' }; } }; });
  await page.keyboard.press('Control+r');
  await message(page, 'What you see is from before the last change').waitFor();
  assert.equal(await page.locator('[data-pity]').count() > 0, true);
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await page.getByRole('button', { name: 'Try again' }).click();
  await becomes(() => page.getByText('What you see is from before the last change').count(), 0);
});

check('the look follows the choice and the system', { scheme: 'light' }, async (page) => {
  const look = () => page.evaluate(() => ({ ...document.documentElement.dataset }));
  await becomes(look, { game: 'genshin', mode: 'light', motion: 'on' });
  await page.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' });
  await becomes(look, { game: 'genshin', mode: 'dark', motion: 'off' });
  await page.keyboard.press('Control+2');
  await becomes(look, { game: 'star_rail', mode: 'dark', motion: 'off' });
});

check('theme, brightness and animations change at once and are kept', { store: { 'wishtory.page': 'settings' } }, async (page) => {
  const background = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const dark = await background();
  await page.getByText('Light', { exact: true }).click();
  await becomes(() => page.evaluate(() => document.documentElement.dataset.mode), 'light');
  assert.notEqual(await background(), dark);
  const light = await background();
  await page.getByLabel('Theme').selectOption('ocean');
  assert.notEqual(await background(), light);
  await page.getByRole('switch', { name: 'Show animations' }).press('Space');
  await becomes(() => page.evaluate(() => document.documentElement.dataset.motion), 'off');
  const chosen = await background();
  await page.reload();
  await becomes(background, chosen);
  assert.equal(await page.evaluate(() => document.documentElement.dataset.motion), 'off');
});

check('a list opened by a key is simply there, one opened by the pointer comes from its button', { store: {}, prefs: { motion: true } }, async (page) => {
  const moves = (selector) => page.locator(selector).evaluate((e) => getComputedStyle(e).animationName);
  const button = page.getByRole('button', { name: 'Lumine' });
  await button.click();
  assert.match(await moves('[role=menu]'), /open/);
  await page.keyboard.press('Escape');
  await button.focus();
  await page.keyboard.press('ArrowDown');
  assert.equal(await moves('[role=menu]'), 'none');
});

check('with animations off nothing moves, not even the shade behind a dialog', { prefs: { motion: false } }, async (page) => {
  await page.getByRole('button', { name: 'Lumine' }).click();
  await page.getByRole('menuitem', { name: 'Use a history link' }).click();
  await page.getByRole('dialog').waitFor();
  const lasting = await page.evaluate(() => ['', '::before', '::backdrop'].map((part) => getComputedStyle(document.querySelector('dialog[open]'), part)).flatMap((s) => [s.animationDuration, s.transitionDuration]));
  assert.deepEqual([...new Set(lasting)], ['0s']);
});

check('a finger leaves no hover behind on what it touched', { }, async (page) => {
  const rules = await page.evaluate(() => {
    const loose = [];
    const walk = (list, inside) => { for (const r of list) {
      if (r.selectorText?.includes(':hover') && !inside) loose.push(r.selectorText);
      if (r.cssRules) walk(r.cssRules, inside || /hover: hover/.test(r.conditionText ?? ''));
    } };
    for (const sheet of document.styleSheets) walk(sheet.cssRules, false);
    return loose;
  });
  assert.deepEqual(rules, []);
});

check('numbers count to the right end', { query: '?gallery' }, async (page) => {
  const number = page.locator('p.number');
  await becomes(() => number.textContent(), '61');
  await page.getByRole('button', { name: 'Count to another number' }).click();
  await becomes(() => number.textContent(), '1,234');
});

await runAll(process.argv.slice(2).join(' '));
app.stop();
console.log(failed ? `${failed} failed` : `all passed: ${ran}`);
process.exit(failed ? 1 : 0);
