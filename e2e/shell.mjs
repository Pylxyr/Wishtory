// Checks what every page stands on, in a real browser on the mock: moving between games, accounts and pages, the
// keyboard, and focus. Run `npm run e2e:shell`; checks.mjs says what else it understands.
import assert from 'node:assert/strict';
import { app, becomes, check, checkSizes, finish, later } from './checks.mjs';
import { atEverySize, misfits, openBrowser, SIZES } from './harness.mjs';

const tab = (page, name) => page.getByRole('tablist').first().getByRole('tab', { name });
const heading = (page) => page.locator('main h1').first();
const focused = (page) => page.evaluate(() => { const e = document.activeElement; return e.id || e.getAttribute('aria-label') || e.textContent.trim(); });
/** How often the page has called a command. */
const calls = (page, cmd) => page.evaluate((cmd) => window.__wishtoryCalls.filter((c) => c.cmd === cmd).length, cmd);
/** Goes through what `steps` do and looks after each one. Whatever does not fit fails the window it happened in. */
const looking = (steps) => async (page) => {
  for (const [what, step] of Object.entries(steps)) {
    await step(page);
    await page.waitForTimeout(150);
    assert.deepEqual(await misfits(page), [], `${what} at ${JSON.stringify(page.viewportSize())}`);
  }
};
const press = (key) => (page) => page.keyboard.press(key);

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

check('every page can be reached and shows itself', {}, async (page) => {
  for (const name of ['History', 'Insights', 'Collection']) {
    await tab(page, name).click();
    await becomes(() => page.locator('#page h2').first().textContent(), name);
  }
  await tab(page, 'Overview').click();
  await page.getByRole('tablist', { name: 'Banners of Genshin Impact' }).waitFor();
  await page.getByRole('button', { name: /^Open settings/ }).click();
  await becomes(() => heading(page).textContent(), 'Wishtory');
  for (const [name, title = name] of [['Import and export', 'Bring your history in'], ['Accounts'], ['Settings', 'Look'], ['About']]) {
    await tab(page, name).click();
    await becomes(() => page.locator('#page h2').first().textContent(), title);
  }
  await page.getByRole('button', { name: 'Zenless Zone Zero' }).click();
  await becomes(() => heading(page).textContent(), 'Zenless Zone Zero');
  await becomes(() => tab(page, 'Overview').getAttribute('aria-selected'), 'true');
});

/**
 * Collects every layout shift, also those the browser forgives as the answer to a click: what moved, from where to where.
 * Left out is what is another game's or account's and only stands where its own words need it: the account's name, which keeps
 * its left edge, the game's name, which keeps its baseline, and the mark under a tab, which every game draws its own way.
 *
 * The Overview's stage is measured and set in the frame that builds it, which the browser counts as a shift although nothing
 * of it was painted before. So the stage is looked at after every frame instead: `__painted` holds each way it was seen. One that
 * was built after the last frame had begun is not looked at yet: nobody has seen it.
 */
const noteShifts = () => {
  window.__shifts = [];
  window.__painted = [''];
  let stages = null, built = 0, frame = 0;
  new MutationObserver(() => {
    const now = document.querySelector('#page .stages');
    if (now !== stages) [stages, built] = [now, performance.now()];
  }).observe(document, { childList: true, subtree: true });
  const next = () => requestAnimationFrame(() => { frame = performance.now(); setTimeout(look); });
  const look = () => {
    next();
    if (built > frame) return;
    const seen = [...document.querySelectorAll('#page .stages :is(h2, .says, .banner, .below)')].map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round).join(); }).join(' ');
    if (seen !== window.__painted.at(-1)) window.__painted.push(seen);
  };
  next();
  const name = (node) => {
    const e = node?.nodeType === 3 ? node.parentElement : node;
    return e ? `${e.localName}.${[...e.classList].join('.')} "${e.textContent.trim().slice(0, 24)}"` : 'what is gone';
  };
  new PerformanceObserver((list) => {
    for (const { sources } of list.getEntries()) for (const { node, previousRect: a, currentRect: b } of sources) {
      const e = node?.nodeType === 3 ? node.parentElement : node;
      if (e?.matches('.place')) continue; // a box that only holds: its button and its words are looked at themselves
      const own = e?.closest('.stages, .strip') ? 'stage' : e?.closest('.reading') ? 'reading' : e?.closest('.account, h1') ? 'words' : !node && a.height <= 16 ? 'mark' : '';
      window.__shifts.push({ own, moved: `${name(node)} ${Math.round(a.x)},${Math.round(a.y)} to ${Math.round(b.x)},${Math.round(b.y)}` });
    }
  }).observe({ type: 'layout-shift', buffered: true });
};
/** The shifts since the last time it was asked, after the browser has had time to draw and to report them; `but` leaves out. */
const shifted = async (page, but = []) => {
  await page.waitForTimeout(400);
  return (await page.evaluate(() => window.__shifts.splice(0))).filter((s) => !but.includes(s.own)).map((s) => s.moved);
};
/** What a change of game may move: see `noteShifts`. */
const OF_ANOTHER_GAME = ['stage', 'words', 'mark'];
/** Each new way the stage was painted since the last time it was asked. A page that is built is painted in one way. */
const repainted = (page) => page.evaluate(() => {
  const ways = window.__painted.slice(1);
  window.__painted.splice(0, window.__painted.length - 1); // the last one is what stands now
  return ways;
});

for (const [width, height] of [[1440, 900], [960, 1008], [640, 480], [1080, 1920]]) check(`nothing jumps at the start or at a change of game, ${width} wide, even with fonts that take their time`, { width, height, mock: noteShifts }, async (page) => {
  await page.route(/\.woff2/, async (route) => { await new Promise((done) => setTimeout(done, 300)); await route.continue(); });
  await page.reload();
  await page.locator('#page h2').first().waitFor();
  assert.deepEqual(await shifted(page, OF_ANOTHER_GAME), [], 'at the start');
  const first = await repainted(page);
  assert.equal(first.length, 1, `the stage at the start: ${first.join(' | ')}`);
  // What does not change from game to game stands exactly where it stood: the rail, the tabs, the button and where the account begins.
  const places = () => page.evaluate(() => [...document.querySelectorAll('header [role=tab], header .primary, .rail button')].map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round).join(); })
    .concat(Math.round(document.querySelector('header .account').getBoundingClientRect().left)));
  const before = await places();
  for (const [key, name] of [['Control+2', 'Honkai: Star Rail'], ['Control+3', 'Zenless Zone Zero'], ['Control+1', 'Genshin Impact']]) {
    await page.keyboard.press(key);
    await becomes(() => heading(page).textContent(), width < 1104 ? name.replace(/^Honkai: | Impact| Zone Zero/g, '') : name);
    await page.locator('#page h2').first().waitFor();
    assert.deepEqual(await shifted(page, OF_ANOTHER_GAME), [], key);
    const seen = await repainted(page);
    assert.equal(seen.length, 1, `the stage, ${key}: ${seen.join(' | ')}`);
    assert.deepEqual(await places(), before, `everything stays at its place, ${key}`);
  }
});

for (const [width, height] of [[1440, 900], [960, 1008], [640, 480], [1080, 1920]]) check(`a refresh answers where it was pressed and nothing else moves, ${width} wide`, { width, height, query: '?slow=1', mock: noteShifts }, async (page) => {
  await page.locator('#page h2').first().waitFor();
  const button = page.locator('header button').last(), box = (l) => l.evaluate((e) => { const r = e.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom }; });
  const beside = () => page.locator('header :is([role=tab], h1, .account), #page, #page .stages').evaluateAll((all) => all.map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y].map(Math.round).join(); }));
  const at = await box(button), before = await beside(), [x, y] = [(at.left + at.right) / 2, (at.top + at.bottom) / 2];
  await shifted(page);
  await page.mouse.click(x, y);
  const stop = page.getByRole('button', { name: 'Cancel refresh' }), words = page.locator('header .reading');
  await becomes(() => words.locator('b').textContent(), '60');
  const [now, said] = [await box(stop), await box(words)];
  assert.ok(now.left <= x && x <= now.right && now.top <= y && y <= now.bottom, 'the way to stop it is where the finger was');
  assert.deepEqual([now.left, now.right, now.top].map(Math.round), [at.left, at.right, at.top].map(Math.round), 'the button keeps its place and its width');
  assert.ok(said.right <= now.left, 'the progress grows to the left of it');
  for (const other of await page.locator('header :is([role=tab], h1, .account)').all()) {
    const o = await box(other);
    assert.ok(o.right <= said.left || o.left >= said.right || o.bottom <= said.top || o.top >= said.bottom, `it covers nothing: ${await other.innerText()}`);
  }
  assert.equal((await words.innerText()).replace(/\s+/g, ' ').trim(), 'Weapon, 60 read');
  const unseen = await words.locator('.wide').evaluateAll((all) => all.map((e) => e.getBoundingClientRect().width <= 1));
  assert.deepEqual(unseen, width < 900 ? [true, true] : [false, false], 'in the smallest window only the number is seen');
  assert.equal(await words.evaluate((e) => [...e.querySelectorAll('*')].concat(e).some((n) => n.scrollWidth > n.clientWidth + 1 && getComputedStyle(n).textOverflow === 'ellipsis')), false, 'its words are not cut off');
  assert.deepEqual(await beside(), before, 'while it runs');
  await page.getByText('10 new pulls saved.').waitFor({ timeout: 10_000 });
  await page.getByRole('button', { name: 'Refresh', exact: true }).waitFor();
  assert.deepEqual(await beside(), before, 'when it is over');
  // What the new pulls change is on the stage and on the tabs of the pools, and the progress changes its own words.
  assert.deepEqual(await shifted(page, ['stage', 'reading']), [], 'from the click to the end');
});

for (const [width, height] of [[960, 1008], [1080, 1920], [1280, 720], [1440, 900]]) for (const name of ['Lumi', 'Wise and Belle of the Random Play shop 4']) check(`the words of a refresh are whole or not there, and the number always is, ${width} wide with a name of ${name.length}`, {
  width, height, mock: `window.__wishtoryMock = { list_accounts: async (_, real) => (await real()).map((a) => ({ ...a, nickname: '${name}' })) };`
}, async (page) => {
  await page.locator('#page h2').first().waitFor();
  const beside = () => page.locator('header, header :is([role=tab], h1, .account, .place button), #page').evaluateAll((all) => all.map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round).join(); }));
  const idle = await beside();
  assert.ok(Number(idle[0].split(',').at(-1)) <= 72, `the bar has one row: ${idle[0]}`);
  /** What somebody sees of the words, and what of that is cut off or lies on something else. */
  const seen = () => page.locator('header .reading').evaluate((e) => {
    const walker = document.createTreeWalker(e, NodeFilter.SHOW_TEXT), room = e.getBoundingClientRect(), text = [], cut = [];
    while (walker.nextNode()) {
      const node = walker.currentNode, range = document.createRange(), around = [];
      for (let p = node.parentElement; p !== e; p = p.parentElement) around.push(p);
      if (!node.data.trim() || around.some((p) => p.offsetWidth <= 1)) continue; // only read out
      range.selectNodeContents(node);
      text.push(node.data);
      const over = (r, box) => r.left < box.left - 1 || r.right > box.right + 1 || r.top < box.top - 1 || r.bottom > box.bottom + 1;
      const boxes = around.filter((p) => getComputedStyle(p).overflow !== 'visible').map((p) => p.getBoundingClientRect()).concat({ left: room.left, right: room.right, top: 0, bottom: document.querySelector('header').getBoundingClientRect().bottom });
      if ([...range.getClientRects()].some((r) => boxes.some((box) => over(r, box)))) cut.push(node.data);
    }
    const sign = e.querySelector('.turning').getBoundingClientRect(); // not what turns in it, whose corners reach further out on the way
    return { text: text.join('').replace(/\s+/g, ' ').trim(), cut, sign: sign.left >= room.left - 1 && sign.right <= room.right + 1 };
  });
  const say = async (now) => {
    await page.evaluate(async (now) => { const { refresh } = await import('/src/lib/state/index.ts'); refresh.state = { phase: 'running', game: 'genshin', message: '', progress: null, cancelling: false, ...now }; }, now);
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
    const it = await seen(), what = JSON.stringify(now);
    assert.deepEqual([it.cut, it.sign], [[], true], what);
    assert.deepEqual(await beside(), idle, `nothing beside it moves, ${what}`);
    return it.text;
  };
  const reading = (pool_label, pulls) => ({ message: `Reading ${pool_label}…`, progress: { pool_label, pool_index: 0, pool_count: 4, pulls } });
  for (const [pool, short] of [['Character Event Wish', 'Character'], ['Chronicled Wish', 'Chronicled']]) for (const [pulls, number] of [[60, '60'], [12345, '12,345']]) {
    const text = await say(reading(pool, pulls));
    assert.ok([number, `${short}, ${number} read`].includes(text), text);
    if (width === 1440) assert.equal(text, `${short}, ${number} read`, 'where there is room it says all');
  }
  for (const words of ['Looking for your history…', 'That link expired. Trying the next one (2 of 3)…', 'A message of the core that is much longer than any bar has room for beside the names of the pages, the account and the button, and that nobody has shortened for it, wherever it came from in the end']) assert.ok([words, ''].includes(await say({ message: words })), words);
  await say({ ...reading('Character Event Wish', 60), cancelling: true });
});

for (const name of ['Belle', 'Account 1', 'No account yet', 'Main account', 'My Europe server']) check(`an account name of ordinary length takes one line, and Refresh stands beside it, at every width: ${name}`, {
  mock: `window.__wishtoryMock = { list_accounts: async (_, real) => ${name === 'No account yet' ? '[]' : `(await real()).map((a) => ({ ...a, nickname: '${name}' }))`} };`
}, async (page) => {
  const running = (on) => page.evaluate(async (on) => {
    const { refresh, session } = await import('/src/lib/state/index.ts');
    refresh.state = on ? { phase: 'running', game: session.game, message: 'Reading Character Event Wish…', progress: { pool_label: 'Character Event Wish', pool_index: 0, pool_count: 4, pulls: 12345 }, cancelling: false } : { phase: 'idle' };
    await new Promise((done) => { requestAnimationFrame(() => setTimeout(done)); }); // the short names of the games come with the first frame of a new size
  }, on);
  const faults = [];
  for (const [key, game] of [[1, 'Genshin'], [2, 'Star Rail'], [3, 'Zenless']]) {
    await page.keyboard.press(`Control+${key}`);
    await becomes(() => page.evaluate(() => document.querySelector('.rail .game[aria-current]').ariaLabel.includes(document.querySelector('h1').textContent) && !document.documentElement.dataset.move), true);
    for (const width of [640, 800, 899, 900, 920, 959, 960, 1000]) {
      await page.setViewportSize({ width, height: 900 });
      for (const on of [false, true]) {
        await running(on);
        const at = await page.evaluate(() => {
          const box = (e) => e.getBoundingClientRect(), name = document.querySelector('header .account .name'), words = document.createRange();
          words.selectNodeContents(name);
          const [button, arrow, lines] = [box(document.querySelector('header .place button')), box(document.querySelector('header .account > :last-child')), new Set([...words.getClientRects()].map((r) => Math.round(r.top)))];
          return { name: name.textContent, lines: lines.size, beside: button.top < box(name).bottom && button.bottom > box(name).top && button.left > arrow.right, arrow: Math.round(arrow.left - box(words).right) };
        });
        if (at.name !== name || at.lines !== 1 || !at.beside || at.arrow > 12) faults.push(`${game}, ${width}${on ? ', a refresh runs' : ''}: ${JSON.stringify(at)}`);
      }
    }
  }
  assert.deepEqual(faults, []);
});

check('a refresh keeps the keyboard where it is, and a second click of a double click does not cancel it', { query: '?slow=1' }, async (page) => {
  const focus = () => page.evaluate(() => document.activeElement.innerText.replace(/\s+/g, ' ').trim());
  await page.getByRole('button', { name: 'Refresh', exact: true }).focus();
  await page.keyboard.down('Enter');
  for (let i = 0; i < 3; i++) await page.keyboard.down('Enter'); // a key that is held down repeats
  await page.keyboard.up('Enter');
  await becomes(focus, 'Cancel refresh');
  assert.equal(await calls(page, 'cancel_refresh'), 0);
  await page.locator('header .reading b').waitFor();
  await page.keyboard.press('Enter');
  await page.getByText(/^Refresh stopped/).waitFor({ timeout: 5000 });
  await becomes(focus, 'Refresh');
  await page.getByRole('button', { name: 'Refresh', exact: true }).dblclick();
  await page.getByRole('button', { name: 'Cancel refresh' }).waitFor();
  await page.waitForTimeout(100);
  assert.equal(await calls(page, 'cancel_refresh'), 1, 'only the Enter before');
});

check('what a key does happens at once: no view transition and nothing that moves in the frame', { mock: () => {
  const start = document.startViewTransition.bind(document);
  window.__moves = 0;
  document.startViewTransition = (change) => { window.__moves++; return start(change); };
} }, async (page) => {
  const moving = () => page.evaluate(() => document.getAnimations().filter((a) => a.effect.target?.closest('header, .rail')).map((a) => a.transitionProperty ?? a.animationName));
  const moves = () => page.evaluate(() => window.__moves);
  for (const [key, where] of [['Control+2', 'overview'], ['Control+3', 'overview'], ['Control+1', 'overview'], ['Control+,', 'settings'], ['F1', 'about'], ['Control+f', 'history']]) {
    await page.keyboard.press(key);
    await becomes(() => page.locator('#page').getAttribute('aria-labelledby'), `page-tab-${where}`);
    assert.deepEqual([await moves(), await moving()], [0, []], key);
  }
  await tab(page, 'History').focus();
  await page.keyboard.press('ArrowRight');
  await becomes(() => tab(page, 'Insights').getAttribute('aria-selected'), 'true');
  assert.deepEqual([await moves(), await moving()], [0, []], 'an arrow on the tabs');
  await tab(page, 'Collection').click(); // a click still shows where one went
  await becomes(moves, 1);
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

/** Whether the focus is on the face of whoever is on the stage, from where the arrow keys walk on. */
const onChosenFace = (page) => page.evaluate(() => document.activeElement.matches('.wall [aria-selected=true]'));

check('after a key that opens another game or page the focus is in the new one', { store: { 'wishtory.page': 'collection' } }, async (page) => {
  const chosen = page.locator('.wall [aria-selected=true]');
  await chosen.focus();
  await page.keyboard.press('Control+2');
  await becomes(() => heading(page).textContent(), 'Honkai: Star Rail');
  await becomes(() => onChosenFace(page), true);
  const first = await chosen.getAttribute('aria-label');
  await page.keyboard.press('ArrowRight');
  await becomes(async () => await chosen.getAttribute('aria-label') !== first && await onChosenFace(page), true);
  await tab(page, 'History').click();
  const pulls = page.getByRole('list', { name: 'Pulls' }), onPulls = () => pulls.evaluate((list) => list === document.activeElement);
  await pulls.focus();
  await page.keyboard.press('Control+3');
  await becomes(() => heading(page).textContent(), 'Zenless Zone Zero');
  await becomes(onPulls, true);
  for (const key of ['Control+,', 'F1']) { // a page with nothing of its own for it takes it itself
    await page.keyboard.press(key);
    await becomes(() => focused(page), 'page');
  }
  await page.keyboard.press('Control+1');
  await becomes(onPulls, true);
  // What is not in the page stays where it is.
  const rail = page.getByRole('button', { name: 'Zenless Zone Zero' });
  await rail.focus();
  await page.keyboard.press('Control+2');
  await becomes(() => heading(page).textContent(), 'Honkai: Star Rail');
  await pulls.waitFor();
  assert.equal(await rail.evaluate((button) => button === document.activeElement), true);
});

check('a face that comes after its page takes the focus, unless something was pressed meanwhile', { store: { 'wishtory.page': 'collection' }, mock: () => {
  window.held = [];
  window.__wishtoryMock = { get_insights: async ({ game }, real) => {
    if (game !== 'genshin') await new Promise((done) => { window.held.push(done); });
    return real();
  } };
} }, async (page) => {
  const answer = () => page.evaluate(() => window.held.splice(0).forEach((done) => done()));
  await page.locator('.wall [aria-selected=true]').focus();
  await page.keyboard.press('Control+2');
  await page.waitForFunction(() => window.held.length);
  await becomes(() => focused(page), 'page');
  await answer();
  await becomes(() => onChosenFace(page), true);
  await page.keyboard.press('Control+3');
  await page.waitForFunction(() => window.held.length);
  await becomes(() => focused(page), 'page');
  await page.keyboard.press('Shift');
  await answer();
  await page.locator('.wall [aria-selected=true]').waitFor();
  await page.waitForTimeout(150);
  assert.equal(await focused(page), 'page');
});

check('Enter on a button in a page that opens another page leaves the focus on the new one', { query: '?accounts=0' }, async (page) => {
  await page.getByRole('button', { name: 'Import a file' }).focus();
  await page.keyboard.press('Enter');
  await tab(page, 'Import and export').waitFor();
  await becomes(() => focused(page), 'page');
});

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

check('each game keeps its own hand: tiles, corners, marks and lines', { prefs: { mode: 'dark' } }, async (page) => {
  const tiles = () => page.evaluate(() => [...document.querySelectorAll('.rail .game')].map((t) => {
    const { borderRadius } = getComputedStyle(t);
    return { borderRadius, cut: getComputedStyle(t).getPropertyValue('--cut-control') };
  }));
  const marks = [];
  for (const [i, cut] of [false, true, false].entries()) {
    await page.keyboard.press(`Control+${i + 1}`);
    await becomes(() => page.evaluate(() => document.querySelector('.rail .game[aria-current]').ariaLabel === document.querySelector('h1').textContent && !document.documentElement.dataset.move), true);
    await page.mouse.move(640, 500);
    const rail = await tiles();
    assert.equal(new Set(rail.map((t) => t.borderRadius)).size, 3);
    assert.deepEqual(rail.map((t) => t.cut), ['0px', '0.5rem', '0px']);
    marks.push(await page.evaluate(() => { const m = getComputedStyle(document.querySelector('[role=tab][aria-selected=true]'), '::after'); return `${m.width.slice(0, 2)} ${m.height} ${m.clipPath.slice(0, 7)}`; }));
    // The corner of the main button is cut in Star Rail only, and the ring around it is whole.
    const button = page.getByRole('button', { name: 'Refresh' });
    await button.focus(); await page.keyboard.press('Shift+Tab'); await page.keyboard.press('Tab');
    const { x, y, width } = await button.boundingBox(), right = x + width;
    const [corner, inside, ring, above] = await colourAt(page, [[right - 2, y + 1], [right - 14, y + 12], [right - 2, y - 3], [right - 60, y - 3]]);
    if (i > 0) assert.equal(alike(corner, inside), !cut, `the corner in game ${i + 1}`);
    if (i > 0) assert.ok(alike(ring, inside) && alike(above, inside), `the ring in game ${i + 1}: ${ring} ${above} ${inside}`);
  }
  assert.equal(new Set(marks).size, 3, marks.join(' | '));
  const stroke = (game) => page.evaluate((g) => { const e = Object.assign(document.createElement('i')); e.dataset.game = g; document.body.append(e); const s = getComputedStyle(e).getPropertyValue('--stroke'); e.remove(); return s; }, game);
  assert.deepEqual([await stroke('genshin'), await stroke('star_rail'), await stroke('zenless')], ['1px', '1px', '2px']);
});

check('each game has its own app icon in the rail, and only the open one stands in a frame', { prefs: { mode: 'dark' } }, async (page) => {
  const tiles = page.locator('.rail .game');
  const icons = () => tiles.evaluateAll((all) => all.map((t) => { const i = t.querySelector('img'); return [t.dataset.game, i?.naturalWidth, new RegExp(`${t.dataset.game}[^/]*\\.png`).test(i?.src)]; }));
  await becomes(icons, [['genshin', 256, true], ['star_rail', 256, true], ['zenless', 256, true]]);
  /** What stands two pixels inside the left edge of each tile, and beside it in the rail. */
  const edges = async () => {
    const at = await tiles.evaluateAll((all) => all.map((t) => { const { x, y, height } = t.getBoundingClientRect(); return [x + 1.5, y + height / 2]; }));
    return colourAt(page, [...at, ...at.map(([x, y]) => [x - 6, y])]);
  };
  const strength = () => tiles.evaluateAll((all) => all.map((t) => Number(getComputedStyle(t.querySelector('img')).opacity)));
  const frames = [];
  for (const theme of ['game', 'ocean']) for (const open of [0, 1, 2]) {
    await page.evaluate(async (theme) => { (await import('/src/lib/state/index.ts')).prefs.themeId = theme; }, theme);
    await page.keyboard.press(`Control+${open + 1}`);
    await page.mouse.move(640, 500);
    await becomes(strength, [0, 1, 2].map((i) => (i === open ? 1 : 0.62)));
    await becomes(() => page.evaluate(() => document.documentElement.dataset.move ?? null), null);
    frames.push((await edges())[open]);
    const framed = await tiles.evaluateAll((all) => all.map((t) => t.getBoundingClientRect().width - t.querySelector('img').getBoundingClientRect().width));
    assert.deepEqual(framed, [0, 1, 2].map((i) => (i === open ? 6 : 0)), 'around the icon, not over it');
  }
  for (const i of [0, 1, 2]) assert.ok(alike(frames[i], frames[i + 3]), 'in the colour of its game, whatever the theme');
  assert.equal(new Set(frames.slice(0, 3).map(String)).size, 3);
  await tiles.nth(0).hover();
  await becomes(strength, [1, 0.62, 1]);
  await page.mouse.move(640, 500);
  // In a contrast theme all of them are as clear as they can be, and the frame alone says which one is open.
  await page.emulateMedia({ forcedColors: 'active' });
  await becomes(strength, [1, 1, 1]);
  const [,, frame,,, beside] = await edges();
  assert.ok(!alike(frame, beside), `${frame} on ${beside}`);
});

check('title, tabs, account and button of the bar stand on one line in every game', {}, async (page) => {
  const feet = () => page.evaluate(() => Object.fromEntries(Object.entries({ title: 'h1', tab: 'header [role=tab] .label', account: 'header .account .name', button: 'header .place .both > span' }).map(([what, where]) => {
    const words = [...document.querySelector(where).childNodes].find((n) => n.nodeType === 3 && n.data.trim()), line = document.createElement('span');
    const foot = Object.assign(document.createElement('span'), { style: 'display:inline-block;width:0;height:0' });
    words.replaceWith(line);
    line.append(foot, words);
    const { bottom } = foot.getBoundingClientRect();
    line.replaceWith(words);
    return [what, bottom];
  })));
  for (const [i, game] of ['Genshin', 'Star Rail', 'Zenless'].entries()) for (const [width, height] of [[640, 480], [960, 504], [1280, 720], [1920, 1080], [3840, 2160], [1080, 1920]]) {
    await page.setViewportSize({ width, height });
    await page.keyboard.press(`Control+${i + 1}`);
    await becomes(() => page.evaluate(() => document.querySelector('.rail .game[aria-current]').ariaLabel.includes(document.querySelector('h1').textContent) && !document.documentElement.dataset.move), true); // a busy PC takes seconds to draw another game in a large window
    await page.evaluate(() => new Promise((done) => { requestAnimationFrame(() => setTimeout(done)); })); // the short names of the games come with the first frame of the new size
    const { tab, ...at } = await feet();
    if (width >= 900) at.tab = tab; // below that the tabs have a row of their own
    const all = Object.values(at);
    assert.ok(Math.max(...all) - Math.min(...all) <= 1, `${game} at ${width}x${height}: ${JSON.stringify(at)}`);
  }
  const before = await feet();
  await page.evaluate(async () => { (await import('/src/lib/state/index.ts')).refresh.state = { phase: 'running', game: 'zenless', message: 'Reading', progress: null, cancelling: false }; });
  await page.getByRole('button', { name: 'Cancel refresh' }).waitFor();
  const { button, ...rest } = before, during = await feet();
  assert.deepEqual({ ...during, button: undefined }, { ...rest, button: undefined }, 'nothing moves when a refresh begins');
  assert.ok(Math.abs(during.button - button) <= 1, `the button stays on the line: ${during.button} and ${button}`);
});

check('news nobody asked for does not push the page: the rail says it until the next change of page', {}, async (page) => {
  await page.locator('#page h2').first().waitFor();
  await page.waitForTimeout(300);
  const top = await pageTop(page), last = page.locator('.rail .tile:not(.game)');
  await page.evaluate(async () => { (await import('/src/lib/state/index.ts')).startup.upgrade = { pulls_saved_twice: 120, safety_copy_id: 'x' }; });
  await becomes(async () => (await last.getAttribute('aria-label')).includes('doubled pulls'), true);
  assert.equal(await last.locator('.dot').count(), 1);
  assert.deepEqual([await pageTop(page), await message(page, 'doubled pulls').count()], [top, 0]);
  await page.keyboard.press('Control+f');
  await message(page, 'doubled pulls').waitFor();
  assert.doesNotMatch(await last.getAttribute('aria-label'), /doubled pulls/);
});

check('a row of tabs stays clear of the mark of the row above it', { query: '?gallery', width: 640, height: 720 }, async (page) => {
  const strip = page.getByRole('tablist', { name: 'Pools' });
  await strip.getByRole('tab', { selected: true }).waitFor();
  const rows = await strip.getByRole('tab').evaluateAll((all) => all.map((e) => { const r = e.getBoundingClientRect(), after = getComputedStyle(e, '::after'); return { top: r.top, end: r.bottom - parseFloat(after.bottom) }; }));
  const below = rows.find((r) => r.top > rows[0].top + 4);
  assert.ok(below, 'the pools take two rows here');
  assert.ok(rows[0].end <= below.top, `the mark ends at ${rows[0].end} and the next row begins at ${below.top}`);
});

check('what cannot be used has lost its colour and its line, whichever part it is', { query: '?gallery' }, async (page) => {
  const looks = await page.evaluate(() => [...document.querySelectorAll('#page :disabled')].map((e) => {
    const part = e.closest('label') ?? e, track = part.querySelector('.track, .box'), words = part.querySelector('b, .label') ?? e;
    return { what: e.ariaLabel || part.textContent.trim(), opacity: getComputedStyle(part).opacity, colour: getComputedStyle(words).color, line: track && getComputedStyle(track).borderColor, filled: track && e.checked && getComputedStyle(track).backgroundColor };
  }));
  const off = await page.evaluate(() => { const e = Object.assign(document.createElement('i'), { style: 'color: var(--off); background: var(--accent)' }); document.body.append(e); const { color, backgroundColor } = getComputedStyle(e); e.remove(); return { color, accent: backgroundColor }; });
  assert.ok(looks.length >= 5, JSON.stringify(looks.map((l) => l.what)));
  for (const { what, opacity, colour, line, filled } of looks) {
    assert.deepEqual([opacity, colour], ['1', off.color], what);
    if (line) assert.match(line, /, 0\)$|transparent/, `${what} has no line`);
    assert.notEqual(filled, off.accent, `${what} has no colour`);
  }
});

/** How much of two pictures of the same thing is clearly different, from 0 to 1. */
const differs = (page, [a, b]) => page.evaluate(async (pictures) => {
  const [one, two] = await Promise.all(pictures.map(async (png) => {
    const picture = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob()), pen = new OffscreenCanvas(picture.width, picture.height).getContext('2d');
    pen.drawImage(picture, 0, 0);
    return pen.getImageData(0, 0, picture.width, picture.height).data;
  }));
  let much = 0;
  for (let i = 0; i < one.length; i += 4) if (Math.abs(one[i] - two[i]) + Math.abs(one[i + 1] - two[i + 1]) + Math.abs(one[i + 2] - two[i + 2]) > 150) much++;
  return much / (one.length / 4);
}, [a, b].map((png) => png.toString('base64')));

check('what is on can be told from what is off in the contrast themes of Windows', { query: '?gallery', width: 1280, height: 900 }, async (page) => {
  const settle = async () => { await page.mouse.move(0, 0); await page.evaluate(() => document.activeElement.blur()); await page.waitForTimeout(250); };
  const area = page.getByRole('region', { name: 'Fields' }), fields = [area.getByRole('checkbox', { name: 'Count everything again' }), area.getByRole('switch', { name: 'Show animations' })];
  for (const colorScheme of ['dark', 'light']) for (const field of fields) {
    await page.emulateMedia({ forcedColors: 'active', colorScheme });
    const drawn = field.locator('xpath=following-sibling::*[1]'), looks = [];
    for (const on of [false, true]) {
      await field.setChecked(on, { force: true });
      await settle();
      looks.push(await drawn.screenshot());
    }
    const much = await differs(page, looks);
    assert.ok(much > 0.05, `${await field.getAttribute('role') ?? 'checkbox'}, ${colorScheme}: ${much}`);
  }
  await fields[0].setChecked(false, { force: true });
  assert.equal(await fields[0].locator('xpath=following-sibling::*[1]').locator('svg').isVisible(), false, 'a box that is not ticked has no tick');
  const slider = area.locator('.slider').first(), places = [];
  for (const key of ['Home', 'End']) { await slider.focus(); await page.keyboard.press(key); await settle(); places.push(await slider.screenshot()); }
  assert.ok(await differs(page, places) > 0.05, 'where a slider stands');
  // One of several: a page, a tab, an option.
  const mark = (tab) => tab.evaluate((e) => { const canvas = document.createElement('i'); canvas.style.background = 'Canvas'; e.append(canvas); const [a, b] = [getComputedStyle(e, '::after').backgroundColor, getComputedStyle(canvas).backgroundColor]; canvas.remove(); return a !== b; });
  assert.equal(await mark(area.getByRole('tab', { selected: true })), true, 'the mark of a tab');
  const tile = page.getByRole('navigation', { name: 'Games and settings' }).getByRole('button', { name: 'Star Rail' }), tiles = [];
  for (const key of ['Control+1', 'Control+2']) { await page.keyboard.press(key); await settle(); tiles.push(await tile.screenshot()); }
  assert.ok(await differs(page, tiles) > 0.3, 'the open game');
  await page.getByRole('button', { name: 'Open a form', exact: true }).click();
  const option = page.getByRole('dialog').locator('label', { hasText: 'UIGF' }), options = [];
  for (const name of ['CSV', 'UIGF']) { await page.getByRole('radio', { name }).check({ force: true }); await settle(); options.push(await option.screenshot()); }
  assert.ok(await differs(page, options) > 0.3, 'the chosen option');
});

check('in the contrast themes of Windows the chosen tab of every game and the dots of news can be seen', {}, async (page) => {
  await page.locator('#page h2').first().waitFor();
  const settle = async () => { await page.mouse.move(0, 0); await page.evaluate(() => document.activeElement.blur()); await page.waitForTimeout(300); };
  /** The strip under the words of a tab, where its mark is. */
  const foot = async (name) => { const { x, y, width, height } = await tab(page, name).boundingBox(); return page.screenshot({ clip: { x, y: y + height - 9, width, height: 10 } }); };
  /** A dot, against the same place without it. */
  const seen = async (dot) => {
    const box = await dot.boundingBox(), there = await page.screenshot({ clip: box });
    await dot.evaluate((e) => { e.style.visibility = 'hidden'; });
    const gone = await page.screenshot({ clip: box });
    await dot.evaluate((e) => { e.style.visibility = ''; });
    return differs(page, [there, gone]);
  };
  for (const colorScheme of ['dark', 'light']) {
    await page.emulateMedia({ forcedColors: 'active', colorScheme });
    for (const game of [1, 2, 3]) {
      const looks = [];
      await page.keyboard.press(`Control+${game}`);
      for (const choose of [() => page.keyboard.press('Control+f'), () => tab(page, 'Overview').click()]) {
        await choose();
        await settle();
        looks.push(await foot('History')); // the same tab, chosen and not
      }
      assert.ok(await differs(page, looks) > 0.04, `the mark of the chosen tab, game ${game}, ${colorScheme}`);
    }
    await page.keyboard.press('Control+1'); // the rail's last button is not the open one, then
    assert.ok(await seen(page.locator('.rail .dot')) > 0.3, `the dot in the rail, ${colorScheme}`);
    await page.keyboard.press('Control+,');
    await settle();
    assert.ok(await seen(page.locator('header .tabs .dot').first()) > 0.3, `the dot of a tab, ${colorScheme}`);
    await page.keyboard.press('Control+1');
  }
});

check('a box that is not available looks like it in the contrast themes of Windows', { query: '?gallery' }, async (page) => {
  for (const colorScheme of ['dark', 'light']) {
    await page.emulateMedia({ forcedColors: 'active', colorScheme });
    const gray = await page.evaluate(() => { const e = Object.assign(document.createElement('i'), { style: 'color: GrayText' }); document.body.append(e); const { color } = getComputedStyle(e); e.remove(); return color; });
    const looks = (name) => page.getByRole('region', { name: 'Fields' }).locator('label.checkbox', { hasText: name }).evaluate((e) => [getComputedStyle(e.querySelector('.label')).color, getComputedStyle(e.querySelector('.box')).borderTopColor, getComputedStyle(e.querySelector('.box svg')).color]);
    assert.deepEqual(await looks('Not possible now'), [gray, gray, gray], colorScheme);
    assert.notEqual((await looks('Count everything again'))[0], gray, colorScheme);
  }
});

check('a hint is read out after the name of its field, and not in it as well', { query: '?gallery' }, async (page) => {
  for (const [role, name] of [['checkbox', 'Count everything again'], ['switch', 'Show animations']]) assert.equal(await page.getByRole('region', { name: 'Fields' }).getByRole(role, { name, exact: true }).count(), 1, name);
});

check('the size check sees a long or centred text however it is put together', { width: 1280, height: 720 }, async (page) => {
  const words = 'These are the words of a text that nobody can read well in one line. '; // 69 letters
  const found = async (html) => {
    await page.locator('#page').evaluate((e, html) => { e.innerHTML = `<div style="width:60rem">${html}</div>`; for (const box of e.querySelectorAll('textarea')) box.value = box.textContent; }, html);
    return (await misfits(page)).join();
  };
  for (const [what, html] of Object.entries({
    'in one piece': `<p style="max-width:none">${words}${words}</p>`,
    'in two sizes': `<p style="max-width:none"><b style="font-size:1.5rem">${words.slice(0, 40)}</b> <small>${words}</small></p>`,
    'in boxes side by side': `<div style="display:flex;gap:0.25rem"><span>${words.slice(0, 50)}</span><span>${words.slice(0, 50)}</span></div>`,
    'in a field': `<textarea style="width:58rem;font-size:0.875rem">${words}${words}</textarea>`
  })) assert.match(await found(html), /signs on a line/, what);
  for (const [what, html] of Object.entries({
    'by its style': `<p style="width:20rem;text-align:center">${words}</p>`,
    'by the box around it': `<div style="display:grid;justify-items:center"><span>${words.slice(0, 60)}</span><span>${words.slice(0, 40)}</span></div>`,
    'in pieces that wrap': `<div style="display:flex;flex-wrap:wrap;justify-content:center;gap:0.25rem;width:22rem">${(words + words).split(' ').map((w) => `<span>${w}</span>`).join('')}</div>`
  })) assert.match(await found(html), /is centred over/, what);
  assert.equal(await found(`<p>${words}${words}</p><div style="display:grid;justify-items:center"><b>78</b><span>of 90 pulls</span></div><div style="display:flex;gap:1.5rem"><span>${words.slice(0, 50)}</span><span>${words.slice(0, 50)}</span></div>`), '', 'what reads well is left alone');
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
      // In a strip the buttons follow the words, and what opens the others stands at the edge. Below the words they begin with them.
      ...[...document.querySelectorAll('.notice:not(.strip) .actions, .notice.strip .end')].map((a) => {
        const words = a.closest('.content').querySelector('.words').getBoundingClientRect(), at = a.getBoundingClientRect();
        return at.top >= words.bottom && !a.matches('.end') ? at.left - words.left : right(a.closest('.content')) - at.right;
      })
    ].map(Math.round);
  });
  assert.ok(gaps.length >= 5, String(gaps));
  assert.deepEqual(gaps.filter((g) => g !== 0), []);
});

check('the arrow of a select field stands inside its box, in the middle of its height', { query: '?gallery' }, async (page) => {
  await page.getByLabel('Sort by').waitFor();
  const [box, sign] = await page.getByLabel('Sort by').evaluate((e) => [e, e.parentElement.querySelector('svg')].map((x) => { const r = x.getBoundingClientRect(); return { top: r.top, bottom: r.bottom, right: r.right, height: r.height }; }));
  assert.ok(sign.top > box.top && sign.bottom < box.bottom && sign.right < box.right, JSON.stringify({ box, sign }));
  assert.ok(Math.abs((sign.top + sign.bottom) - (box.top + box.bottom)) <= 2, 'in the middle of its height');
});

check('on a light look the soft pity to come is seen in the small dials too, and is not taken for what is spent', { scheme: 'light', prefs: { mode: 'light' } }, async (page) => {
  const strokes = await page.locator('.mini.genshin').first().evaluate((dial) => [...dial.querySelectorAll('path')].map((path) => {
    const { stroke, strokeWidth } = getComputedStyle(path);
    return { kind: path.getAttribute('class').split(' ').filter((c) => !c.startsWith('svelte')).join(' '), stroke, width: parseFloat(strokeWidth) };
  }));
  // 3:1 on #e4e5f3, the darkest surface of a light look, for a solid colour.
  const light = (rgb) => rgb.slice(0, 3).reduce((sum, v, i) => sum + [0.2126, 0.7152, 0.0722][i] * (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4), 0);
  const seen = strokes.filter((p) => p.kind.startsWith('soft') && /^rgb\(/.test(p.stroke) && (light([228, 229, 243]) + 0.05) / (light(p.stroke.match(/\d+/g).map(Number)) + 0.05) >= 3);
  assert.equal(seen.length, 1, JSON.stringify(strokes));
  const reached = strokes.find((p) => p.kind === 'lit');
  assert.ok(seen[0].width < reached.width / 2, `to come ${seen[0].width}, spent ${reached.width}`);
});

check('a theme is chosen by seeing it: each swatch has its base and accent, and the arrows choose', { query: '?gallery' }, async (page) => {
  const group = page.getByRole('radiogroup', { name: 'Theme' }), radios = group.getByRole('radio');
  await radios.first().waitFor({ state: 'attached' });
  const names = await radios.evaluateAll((all) => all.map((e) => e.closest('label').textContent.trim()));
  assert.deepEqual([names.length, names[0]], [11, 'Follow the game']);
  assert.equal(await radios.first().isChecked(), true);
  // What each one shows are the colours it gives, in the brightness that is on.
  const wrong = () => page.evaluate(async () => {
    const [{ palette, THEMES, FOLLOW_GAME }, { theme }] = await Promise.all([import('/src/lib/domain/themes.ts'), import('/src/lib/state/index.ts')]);
    const as = (colour) => { const e = Object.assign(document.createElement('i'), { style: `color: ${colour}` }); document.body.append(e); const rgb = getComputedStyle(e).color; e.remove(); return rgb; };
    return [{ id: FOLLOW_GAME, games: ['genshin', 'star_rail', 'zenless'] }, ...THEMES.map((t) => ({ id: t.id, games: ['genshin'] }))].flatMap(({ id, games }) => {
      const picture = document.querySelector(`input[value="${id}"]`).closest('label').querySelector('.picture');
      const want = games.map((game) => palette(id, theme.dark, game)), surface = getComputedStyle(picture, '::before').backgroundImage + getComputedStyle(picture, '::before').backgroundColor;
      const accents = [...picture.querySelectorAll('.accent')].map((e) => getComputedStyle(e).backgroundColor);
      return want.every((c) => surface.includes(as(c.bg))) && accents.join() === want.map((c) => as(c.accent)).join() ? [] : [id];
    });
  });
  for (const mode of ['Dark', 'Light']) {
    await page.getByRole('radio', { name: mode }).check({ force: true });
    await becomes(async () => (await wrong()).join(), '');
  }
  const accent = () => page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--accent'));
  const before = await accent();
  await radios.first().focus();
  await page.keyboard.press('ArrowRight');
  assert.equal(await group.getByRole('radio', { name: 'Teyvat' }).isChecked(), true);
  await page.keyboard.press('ArrowRight');
  await becomes(async () => (await accent()) !== before, true);
  // In a contrast theme the pictures keep their colours, and the chosen one is still told from the others.
  await page.emulateMedia({ forcedColors: 'active', colorScheme: 'dark' });
  await page.evaluate(() => document.activeElement.blur());
  const chosen = group.locator('label:has(:checked) .picture'), look = () => chosen.screenshot();
  const on = await look();
  await group.getByRole('radio', { name: 'Teyvat' }).check({ force: true });
  const off = await group.locator('label', { hasText: 'Astral' }).locator('.picture').screenshot();
  assert.ok(await differs(page, [on, off]) > 0.04, 'the chosen swatch is marked');
});

for (const width of [640, 960, 1440]) check(`the swatches of the themes stand in even columns, and choosing one moves none, ${width} wide`, { query: '?gallery', width }, async (page) => {
  const group = page.getByRole('radiogroup', { name: 'Theme' }), names = ['Follow the game', 'Astral', 'Teyvat'];
  const tiles = () => group.locator('label').evaluateAll((all) => all.map((e) => { const r = e.getBoundingClientRect(); return { x: Math.round(r.x * 10) / 10, y: Math.round(r.y), width: Math.round(r.width * 10) / 10, cut: e.scrollWidth > e.clientWidth }; }));
  await group.getByRole('radio').first().waitFor({ state: 'attached' });
  const first = await tiles(), row = first.filter((t) => t.y === first[0].y).map((t) => t.x);
  assert.ok(row.length > 2 && row.length < first.length, `several rows: ${row.length} of ${first.length}`);
  assert.deepEqual([...new Set(first.map((t) => t.width))].length, 1, 'all are equally wide');
  assert.deepEqual(first.filter((t) => t.cut || !row.includes(t.x)), [], 'each stands under one of the first row, with its whole name');
  for (const name of names.reverse()) {
    await group.getByRole('radio', { name }).check({ force: true });
    assert.deepEqual(await tiles(), first, name);
  }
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
  const pages = page.getByRole('tablist').first();
  assert.equal(await pages.getByRole('tab', { selected: true }).count(), 1);
  assert.equal(await pages.locator('[role=tab][tabindex="0"]').count(), 1);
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
  assert.match(await focused(page), /^Import or export$/);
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

  await button.click(); // what scrolls elsewhere, such as the messages in the corner when one more comes, is no reason to go
  await menu.waitFor();
  await page.getByRole('list', { name: 'Example rows' }).evaluate((e) => { let box = e; while (box.scrollHeight <= box.clientHeight) box = box.parentElement; box.scrollTop = 200; });
  await page.waitForTimeout(100);
  assert.equal(await menu.count(), 1);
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

check('what is said while a dialog is open stands in it, and can be read and closed there', { query: '?gallery' }, async (page) => {
  const corner = page.getByRole('region', { name: 'Messages' }), dialog = page.getByRole('alertdialog'), count = (place) => place.locator('[data-message]:not([inert])').count();
  await say(page, ['error', 'From before']);
  await page.locator('#dialog-button').click();
  await say(page, ...['The first one', 'The second one', 'The third one'].map((words) => ['error', words]), ['ok', 'Saved']);
  const stands = () => standing(page, 'dialog');
  await becomes(stands, ['Saved', 'The third one']); // the last note, and the last error with a count of the others
  assert.equal(await count(corner), 1, 'what was said before stays where it is, like the rest of the page');
  assert.deepEqual(await misfits(page), []);
  // By pointer: the message goes, and the dialog stays.
  await message(page, 'Saved').getByRole('button', CLOSE).click();
  await becomes(stands, ['The third one']);
  assert.equal(await dialog.count(), 1);
  // By key: Tab goes from the body over the message to the buttons, and focus never leaves the dialog.
  await dialog.getByRole('switch').focus();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await becomes(() => page.evaluate(() => document.activeElement.querySelector('.text')?.textContent), 'The second one');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await becomes(stands, ['The first one']);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await becomes(stands, []);
  assert.equal(await dialog.getByRole('switch').evaluate((e) => document.activeElement === e), true, 'after the last one it is back in the field somebody was in');
  // The same words again, which stand in the corner and cannot be reached there now.
  await say(page, ['error', 'From before']);
  await becomes(async () => [await count(corner), await count(dialog)], [0, 1]);
  await page.keyboard.press('Escape');
  await becomes(() => dialog.count(), 0);
  await becomes(() => count(corner), 1); // nobody has closed it, so it goes on in the corner
  await corner.getByRole('button', { name: 'Close this message' }).click();
  await becomes(() => count(corner), 0);
});

checkSizes('a message in a dialog covers none of its buttons, in every window', {
  query: '?gallery',
  act: async (page, size) => {
    await page.locator('#dialog-button').click();
    await page.evaluate(async () => { const { toasts } = await import('/src/lib/state/index.ts'); toasts.ok('10 new pulls saved.'); toasts.error({ code: 'database', message: 'Your saved history could not be read or changed. Try again; if it keeps happening, restart Wishtory. (database is locked)' }); });
    await message(page, 'Your saved history').waitFor();
    await page.waitForTimeout(100);
    assert.deepEqual(await misfits(page), [], `${size}`);
    const under = await page.locator('dialog button').evaluateAll((all) => all.filter((b) => { const r = b.getBoundingClientRect(); return !b.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); }).map((b) => b.ariaLabel ?? b.textContent.trim()));
    assert.deepEqual(under, [], `cannot be pressed at ${size}`);
  }
});
checkSizes('a dialog starts in its first field, also where all of it has to scroll', {
  sizes: [[320, 240], [490, 320], [640, 480], [1280, 720]],
  act: async (page, size) => {
    await page.getByRole('button', { name: /^Account:/ }).click();
    await page.getByRole('menuitem', { name: 'Use a history link' }).click();
    const field = page.getByRole('textbox', { name: 'Address' });
    await becomes(() => field.evaluate((e) => document.activeElement === e), true);
    const { y, height } = await field.boundingBox();
    assert.ok(y >= 0 && y + height <= size[1], `${size}: it is in view`);
  }
});
/** Two messages, the longest the core can have, and the field with focus is in view with its name and its words. */
const twoSaid = async (page) => {
  await page.evaluate(async () => { const { toasts } = await import('/src/lib/state/index.ts'); toasts.ok('10 new pulls saved.'); toasts.error({ code: 'database', message: 'Your saved history could not be read or changed. Try again; if it keeps happening, restart Wishtory. (database is locked)' }); });
  await message(page, 'Your saved history').waitFor();
  await page.waitForTimeout(100);
};
const wholeInView = async (page, what) => {
  await page.waitForTimeout(100);
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))); // a busy PC may not have drawn it yet
  const { over, ...at } = await page.evaluate(() => {
    const box = (e) => { const { top, bottom } = e.getBoundingClientRect(); return { top: Math.round(top), bottom: Math.round(bottom) }; };
    const now = document.activeElement, whole = now.closest('.field, fieldset') ?? now.closest('label'), { x, y, width, height } = whole.getBoundingClientRect();
    return {
      field: whole.textContent.trim().slice(0, 60), whole: box(whole), body: box(document.querySelector('dialog .body')), said: box(document.querySelector('dialog [data-message]')),
      over: [y + 2, y + height - 2].every((y) => whole.contains(document.elementFromPoint(x + Math.min(width / 2, 20), y)))
    };
  });
  assert.ok(over && at.whole.top >= at.body.top && at.whole.bottom <= at.body.bottom && at.said.top - at.whole.bottom >= 12, `${what}: ${JSON.stringify(at)}`);
};
const LOW = [[490, 480], [640, 480], [960, 504]];
checkSizes('the field somebody is in stays in view with its name and what is wrong with it, whatever a message takes', {
  sizes: [...LOW, ...SIZES.slice(2)],
  act: async (page, size) => {
    await page.getByRole('button', { name: /^Account:/ }).click();
    await page.getByRole('menuitem', { name: 'Use a history link' }).click();
    await page.getByRole('textbox', { name: 'Address' }).pressSequentially('http://wrong');
    await twoSaid(page);
    await wholeInView(page, `${size}, when they come`);
    await page.keyboard.press('Enter');
    await page.getByRole('dialog').getByText('This does not begin with').waitFor();
    await wholeInView(page, `${size}, when it is wrong`);
    await page.locator('dialog .body').evaluate((e) => { e.scrollTop = 0; });
    await page.getByRole('button', { name: 'Read pulls' }).click();
    await wholeInView(page, `${size}, when that is said again`);
  }
});
checkSizes('the field of a dialog is in view also when a message comes in the moment it opens', {
  sizes: LOW,
  act: async (page, size) => {
    await page.evaluate(async () => { const { refresh, toasts } = await import('/src/lib/state/index.ts'); refresh.openLink(); for (let i = 0; i < 999 && !document.querySelector('dialog[open]'); i++) await null; /* before anything is drawn */ toasts.error({ code: 'database', message: 'Your saved history could not be read or changed. Try again; if it keeps happening, restart Wishtory. (database is locked)' }); });
    await message(page, 'Your saved history').waitFor();
    await wholeInView(page, `${size}`);
  }
});
checkSizes('every field of a dialog is in view with its words when it has focus, in low windows too', {
  sizes: [...LOW, [1080, 1920]], query: '?gallery',
  act: async (page, size) => {
    await page.getByRole('button', { name: 'Open a form at its name' }).click();
    await page.getByRole('textbox', { name: 'Name', exact: true }).pressSequentially('pulls.csv');
    await twoSaid(page);
    await page.getByRole('textbox', { name: 'Name', exact: true }).fill('');
    await page.getByRole('button', { name: 'Save file' }).click();
    await page.getByRole('dialog').getByText('Give the file a name first.').waitFor();
    await wholeInView(page, `${size}, with words that were not there before`);
    const seen = [];
    for (let i = 0; i < 12; i++) {
      await page.keyboard.press('Shift+Tab');
      if (!(await page.evaluate(() => document.activeElement.matches('dialog .body input')))) continue;
      await wholeInView(page, `${size}`);
      seen.push(await page.evaluate(() => document.activeElement.type));
    }
    assert.deepEqual([...new Set(seen)].sort(), ['checkbox', 'radio', 'text'], `${size}`);
  }
});
check('a dialog starts where nothing is lost by the next key, or where its page says', { query: '?gallery' }, async (page) => {
  const now = () => page.evaluate(() => { const e = document.activeElement; return [e.type, e.value]; });
  await page.getByRole('button', { name: 'Open a form', exact: true }).click();
  await becomes(now, ['radio', 'csv']); // not the link, not the field that cannot be used, and the option that is chosen
  await page.keyboard.press('Space');
  assert.equal(await page.getByRole('radio', { name: 'CSV' }).isChecked(), true);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Open a form at its name' }).click();
  await becomes(now, ['text', '']);
});
check('a click on what is partly below the edge of a dialog counts: nothing scrolls between press and release', { query: '?gallery', width: 640, height: 480 }, async (page) => {
  await page.getByRole('button', { name: 'Open a form', exact: true }).click();
  const box = page.getByRole('dialog').getByRole('checkbox', { name: 'Save the pictures too' }), body = page.locator('dialog .body');
  await page.getByRole('dialog').evaluate((e) => Promise.all(e.getAnimations().map((a) => a.finished))); // it stands where it stays
  const edge = await box.evaluate((e) => { // 18 of its pixels show
    const body = e.closest('.body');
    body.scrollTop += e.getBoundingClientRect().top + 18 - body.getBoundingClientRect().bottom;
    return { x: e.getBoundingClientRect().x + 10, y: body.getBoundingClientRect().bottom };
  });
  const at = await body.evaluate((e) => e.scrollTop);
  await page.mouse.move(edge.x, edge.y - 3);
  await page.mouse.down();
  await page.waitForTimeout(100);
  assert.equal(await body.evaluate((e) => e.scrollTop), at, 'it waits for the release');
  await page.mouse.up();
  assert.equal(await box.isChecked(), true);
  await becomes(() => box.evaluate((e) => e.getBoundingClientRect().bottom <= e.closest('.body').getBoundingClientRect().bottom), true); // and then all of it can be seen
});
check('Enter that is held down sends no form of a dialog, whoever gets the focus meanwhile', { query: '?gallery' }, async (page) => {
  await page.getByRole('button', { name: 'Open a form', exact: true }).click();
  await page.evaluate(() => { // a page with a form of its own, which knows nothing of all this
    const form = document.createElement('form');
    form.innerHTML = '<label>Of a page <input id="own"></label>';
    window.sent = 0;
    form.onsubmit = (e) => { e.preventDefault(); window.sent++; };
    document.querySelector('dialog .body').append(form);
  });
  const field = page.locator('#own'), sent = () => page.evaluate(() => window.sent);
  await field.focus();
  await page.evaluate(async () => { (await import('/src/lib/state/index.ts')).toasts.error({ code: 'file', message: 'An error' }); });
  await message(page, 'An error').getByRole('button', { name: 'Close this message' }).focus();
  await page.keyboard.down('Enter');
  await becomes(() => field.evaluate((e) => document.activeElement === e), true);
  for (let i = 0; i < 3; i++) await page.keyboard.down('Enter');
  assert.equal(await sent(), 0);
  await page.keyboard.up('Enter');
  await page.keyboard.press('Enter');
  assert.equal(await sent(), 1);
});
/** Lets the app say something, as a page does: `['error', 'The words', { about: 'export' }]`. */
const say = (page, ...all) => page.evaluate(async (all) => {
  const { toasts } = await import('/src/lib/state/index.ts');
  for (const [kind, words, said] of all) toasts[kind](kind === 'error' ? { code: said?.code ?? 'file', message: words } : words, said);
}, all);
const CLOSE = { name: 'Close this message' };
/** The words of every message that stands in the corner or in a dialog, from the top. */
const standing = (page, where = '.toasts') => page.locator(`${where} [data-message]:not([inert]) .text`).allTextContents();

check('an error stays in sight whatever else is said, and goes for good once its action has worked', { query: '?gallery' }, async (page) => {
  const FAILED = 'The export could not be saved.';
  for (const where of ['.toasts', 'dialog']) {
    if (where === 'dialog') await page.locator('#dialog-button').click();
    await say(page, ['error', FAILED, { about: 'export' }], ['ok', 'Nickname saved.'], ['info', 'A game catalog update is waiting.']);
    await becomes(async () => (await standing(page, where)).includes(FAILED), true);
    for (const words of [FAILED, 'A game catalog update is waiting.']) assert.equal(await message(page, words).locator('.text').isVisible(), true, `${where}: ${words}`);
    // Another action that fails hides it only behind a count, and one that works takes only its own error away.
    await say(page, ['error', 'The nickname could not be saved.', { about: 'nickname' }]);
    await page.locator(where).getByRole('button', { name: '1 more error' }).waitFor();
    await say(page, ['ok', 'Nickname saved.', { about: 'nickname' }]);
    await becomes(async () => (await standing(page, where)).includes('The nickname could not be saved.'), false);
    await becomes(async () => (await standing(page, where)).includes(FAILED), true);
    await say(page, ['ok', 'Export saved.', { about: 'export' }]);
    await becomes(async () => (await standing(page, where)).includes(FAILED), false);
    assert.equal((await standing(page, where)).at(-1), 'Export saved.', where);
  }
});
checkSizes('many unread errors fold into one, can all be read, and never cover the page bar', {
  sizes: [[640, 480], [960, 504], [1440, 900]],
  act: async (page, size) => {
    const LONG_ERROR = 'could not be read or changed. Try again; if it keeps happening, restart Wishtory. (database is locked)';
    await say(page, ...['first', 'second', 'third', 'fourth'].map((which) => ['error', `The ${which} file ${LONG_ERROR}`, { code: 'database' }]));
    const more = page.getByRole('button', { name: '3 more errors' }), stand = async () => (await standing(page)).map((words) => words.split(' ')[1]);
    await more.waitFor();
    assert.deepEqual(await stand(), ['fourth']);
    const under = await page.locator('header').evaluate((e) => e.getBoundingClientRect().bottom);
    const free = async (when) => {
      await page.waitForTimeout(300);
      const [box, tops] = await page.locator('.toasts').evaluate((e) => [e.getBoundingClientRect().top, [...e.querySelectorAll('[data-message]')].map((one) => one.getBoundingClientRect().top)]);
      assert.ok(Math.max(box, Math.min(...tops)) >= under, `${size}, ${when}: ${JSON.stringify([box, tops, under])}`);
      assert.deepEqual(await misfits(page), [], `${size}, ${when}`);
    };
    await free('folded');
    await more.click();
    await becomes(stand, ['first', 'second', 'third', 'fourth']);
    await free('unfolded');
    await message(page, 'The first file').getByRole('button', CLOSE).click(); // it can be reached, and only it goes
    await becomes(stand, ['second', 'third', 'fourth']);
    await page.getByRole('button', { name: '2 more errors' }).click();
    await becomes(stand, ['fourth']);
    await message(page, 'The fourth file').getByRole('button', CLOSE).click();
    await becomes(stand, ['third']); // the ones nobody has read come forward
    await page.getByRole('button', { name: '1 more error' }).waitFor();
  }
});
check('the second click of a double click presses nothing that has come into the same place meanwhile', {
  query: '?gallery&upgraded=120', width: 1280, height: 720,
  mock: () => { window.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'failed', error: { code: 'auth_expired', message: 'x' } }) }; }
}, async (page) => {
  /** As slow as a double click can be, so that the next message has come by then. */
  const twice = async (cross) => {
    const { x, y, width, height } = await cross.boundingBox();
    await page.mouse.click(x + width / 2, y + height / 2);
    await page.waitForTimeout(350);
    await page.mouse.down({ clickCount: 2 });
    await page.mouse.up({ clickCount: 2 });
    await page.waitForTimeout(300);
  };
  for (const where of ['.toasts', 'dialog']) {
    if (where === 'dialog') {
      await twice(page.locator('#dialog-button')); // the second one is beside the dialog, where a click closes it
      assert.equal(await page.getByRole('alertdialog').count(), 1);
      await page.evaluate(() => { window.pressed = []; document.querySelector('dialog').addEventListener('click', (e) => window.pressed.push(e.target.closest('button')?.ariaLabel ?? e.target.tagName)); });
    }
    await say(page, ['error', `First in ${where}`], ['error', `Second in ${where}`]);
    await becomes(async () => (await standing(page, where)).at(-1), `Second in ${where}`);
    await page.waitForTimeout(300);
    await twice(message(page, `Second in ${where}`).getByRole('button', CLOSE));
    assert.deepEqual((await standing(page, where)).filter((words) => words.endsWith(where)), [`First in ${where}`], where);
    await message(page, `First in ${where}`).getByRole('button', CLOSE).click();
    await becomes(async () => (await standing(page, where)).length, 0);
  }
  assert.deepEqual(await page.evaluate(() => window.pressed), ['Close this message', 'Close this message'], 'the dialog gets lower, and what is under the pointer then was not meant');
  // The strip above the page: the next message comes to where the first one stood.
  await page.keyboard.press('Escape');
  await page.keyboard.press('Control+r');
  await message(page, 'Genshin could not be refreshed').waitFor();
  await twice(message(page, 'Genshin could not be refreshed').getByRole('button', CLOSE));
  assert.equal(await message(page, '120 doubled pulls').locator('visible=true').count(), 1);
});
check('"Copy error details" says so on its own button, once, and the error stays where it is', { query: '?gallery' }, async (page) => {
  for (const where of ['.toasts', 'dialog']) {
    if (where === 'dialog') await page.locator('#dialog-button').click();
    const PROBLEM = `Something unexpected in ${where}`;
    await say(page, ['error', PROBLEM, { code: 'other' }]);
    const copy = message(page, PROBLEM).getByRole('button', { name: 'Copy error details' });
    await copy.click();
    await becomes(async () => (await page.getByRole('tooltip').allInnerTexts()).join(), 'Copied');
    assert.deepEqual(await standing(page, where), [PROBLEM], `${where}: no message of its own`);
    // Read out once: one text in one live region.
    assert.equal(await page.getByText('Copied', { exact: true }).evaluateAll((all) => all.filter((e) => e.closest('[role=status], [aria-live]:not([aria-live=off])')).length), 1, where);
    assert.match(await page.evaluate(() => navigator.clipboard.readText()), /Error: other/);
    await page.mouse.move(10, 10);
    await message(page, PROBLEM).getByRole('button', CLOSE).click();
  }
});
check('a message closed by a click leaves focus on nothing a key would press, and none waits for ever', {}, async (page) => {
  const say = (kind, words) => page.evaluate(async ([kind, words]) => (await import('/src/lib/state/index.ts')).toasts[kind](kind === 'error' ? { code: 'file', message: words } : words), [kind, words]);
  const left = () => page.getByRole('region', { name: 'Messages' }).locator('[data-message]').count();
  await page.clock.install();
  await say('info', 'A note');
  await say('error', 'An error');
  await say('info', 'Another note');
  await message(page, 'An error').getByRole('button', { name: 'Close this message' }).click();
  await becomes(left, 2);
  assert.equal(await page.evaluate(() => document.activeElement.id || document.activeElement.tagName), 'page');
  await page.mouse.move(10, 10);
  await page.clock.runFor(11_000);
  await becomes(left, 0);
  // Focus that somebody left behind with a click, and that the window gives back later, holds nothing either.
  await say('error', { code: 'other', message: 'x' });
  await say('info', 'A later note');
  await page.mouse.click(700, 500);
  await page.evaluate(() => { document.querySelector('.toasts [data-message] button').focus(); });
  await page.clock.runFor(11_000);
  await becomes(left, 1);
});
check('closing the message of a dialog sends nothing and changes nothing', { query: '?gallery' }, async (page) => {
  const dialog = page.getByRole('dialog'), say = () => page.evaluate(async () => { (await import('/src/lib/state/index.ts')).toasts.error({ code: 'file', message: 'An error' }); });
  // By a click, after a click on a box: the next key must not change that box, which shows no ring.
  await page.getByRole('button', { name: 'Open a form', exact: true }).click();
  const pictures = dialog.getByRole('checkbox', { name: 'Save the pictures too' });
  await pictures.click({ force: true });
  await say();
  await message(page, 'An error').getByRole('button', { name: 'Close this message' }).click();
  await becomes(() => page.evaluate(() => document.activeElement.tagName), 'DIALOG');
  await page.keyboard.press('Space');
  assert.equal(await pictures.isChecked(), true);
  await page.keyboard.press('Escape');
  // By Enter that is held down: it goes on in the field, and must not send the form.
  await page.getByRole('button', { name: /^Account:/ }).click();
  await page.getByRole('menuitem', { name: 'Use a history link' }).click();
  const field = dialog.getByRole('textbox', { name: 'Address' });
  await field.fill('https://example.com/?authkey=x');
  await say();
  await message(page, 'An error').getByRole('button', { name: 'Close this message' }).focus();
  await page.keyboard.down('Enter');
  await becomes(() => field.evaluate((e) => document.activeElement === e), true);
  await page.keyboard.down('Enter');
  await page.waitForTimeout(100);
  assert.equal(await dialog.count(), 1);
  await page.keyboard.up('Enter');
  await page.keyboard.press('Enter');
  await dialog.waitFor({ state: 'detached' });
});
check('a click beside the list of messages closes it and leaves focus alone', { ...troubled, width: 1280, height: 720 }, async (page) => {
  await page.keyboard.press('Control+r');
  const more = page.getByRole('button', { name: '2 more messages' }), others = page.locator('#more-messages');
  for (const [x, y] of [[700, 30], [40, 400]]) {
    await more.click();
    await others.waitFor();
    await page.mouse.click(x, y);
    await others.waitFor({ state: 'hidden' });
    assert.equal(await more.evaluate((e) => document.activeElement === e), false);
    await page.keyboard.press('Space');
    assert.equal(await others.isVisible(), false);
  }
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
  sizes: [[375, 812], ...SIZES], query: '?gallery',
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
  await page.evaluate(async () => { (await import('/src/lib/state/index.ts')).refresh.state = { phase: 'failed', game: 'genshin', error: { code: 'auth_expired', message: 'The sign-in in the history link has ended.' } }; });
  await message(page, 'Genshin could not be refreshed').waitFor();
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
  await page.locator('header .reading').getByText(/^Genshin:/).waitFor();
  await page.locator('header .reading b').waitFor(); // the mock forgets a wish to stop that comes before it has begun
  await page.getByRole('button', { name: 'Cancel refresh' }).click();
  await page.getByText(/^Genshin: Refresh stopped/).waitFor({ timeout: 5000 });
  assert.equal(await page.getByRole('button', { name: 'Refresh', exact: true }).count(), 1);
});

check('a failed refresh says what to do next', {
  mock: () => { window.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'failed', error: { code: 'auth_expired', message: 'The history link has expired.' } }) }; }
}, async (page) => {
  await page.keyboard.press('Control+r');
  const told = message(page, 'Genshin could not be refreshed: the sign-in has ended');
  await told.getByText('In Genshin, open Wish, then History. Refresh once it loads.').waitFor();
  assert.ok(!(await told.innerText()).includes('The history link has expired.'), 'the core gives the same advice for all three games at once');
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
  await page.getByRole('checkbox', { name: 'Download all pulls again' }).check(); // counts with the button, so it is no switch
  assert.equal(await page.getByRole('dialog').getByRole('switch').count(), 0);
  await page.getByRole('button', { name: 'Read pulls' }).click();
  await page.locator('header .reading').getByText(/Reading|Character/).waitFor();
  assert.ok(!(await page.content()).includes('SECRET'));
  assert.ok(!(await page.evaluate(() => JSON.stringify(localStorage))).includes('SECRET'));
  assert.equal(await page.evaluate(() => window.__wishtoryCalls.find((c) => c.cmd === 'fetch_history').args.full), true);
  await page.getByText('10 new pulls saved.').waitFor({ timeout: 8000 });
  await open();
  assert.equal(await page.getByRole('textbox', { name: 'Address' }).inputValue(), '');
});

check('scroll comes back where it was left', { query: '?gallery', height: 700 }, async (page) => {
  await page.locator('#page').evaluate((e) => { e.scrollTop = 400; });
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))); // the browser says that it scrolled with the next frame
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

check('a painting wider than its place does not make the page wider', { query: '?gallery', width: 375, height: 812 }, async (page) => {
  const painting = page.locator('.painting.visible img').first();
  await painting.waitFor();
  await painting.scrollIntoViewIfNeeded();
  assert.ok(await painting.evaluate((e) => e.getBoundingClientRect().width > innerWidth), 'the picture is wider than the window');
  assert.deepEqual(await misfits(page), []);
});

check('pictures stay after the catalog is loaded again', { query: '?gallery' }, async (page) => {
  await page.getByRole('heading', { name: 'Items' }).scrollIntoViewIfNeeded(); // pictures far below wait until somebody comes near
  const shown = () => page.evaluate(() => [...document.querySelectorAll('[aria-label="Unknown item"]')].length + [...document.querySelectorAll('.icon :is(img, canvas)')].filter((i) => getComputedStyle(i).opacity === '1').length);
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

/** The start fails with the longest thing the Rust side can have to say, and what to do about it can be read and pressed. */
const failedStart = {
  query: '?start=fails',
  act: async (page, size) => {
    const again = page.getByRole('button', { name: 'Try again' });
    assert.deepEqual(await page.getByRole('heading', { level: 1 }).allTextContents(), ['Wishtory could not start'], `${size}`);
    assert.deepEqual(await misfits(page), [], `at the top, ${size}`);
    await again.scrollIntoViewIfNeeded();
    const { y, height } = await again.boundingBox();
    assert.ok(y >= 0 && y + height <= size[1], `${size}: the button can be reached`);
    const name = await page.locator('main.failed .muted').evaluate((e) => { // it has to be found in a folder, so it is not cut in two
      const node = [...e.childNodes].find((n) => n.nodeType === 3 && n.data.startsWith('wishtory.sqlite')), range = document.createRange();
      range.setStart(node, 0); range.setEnd(node, 'wishtory.sqlite'.length);
      return range.getClientRects().length;
    });
    assert.equal(name, 1, `${size}: the name of the file stands on one line`);
    const quoted = await page.locator('main.failed .muted').evaluate((e) => [...e.querySelectorAll('.whole')].map((name) => [name.textContent, Math.round(name.getBoundingClientRect().height / parseFloat(getComputedStyle(name).lineHeight))]));
    assert.deepEqual(quoted, [['"2026-12-23-1830.db"', 1], ['"wishtory.sqlite".', 1]], `${size}: names in quotes stay in one piece`);
    assert.ok((await page.locator('main.failed .muted').innerText()).includes('copy "2026-12-23-1830.db" from C:\\Users\\Lumine'), 'and can be copied as they are');
  }
};
checkSizes('a start that fails fits every window, however much there is to say about it', failedStart);
checkSizes('a start that fails fits a window that was zoomed in', { ...failedStart, sizes: [[490, 320], [320, 240]] });

later('trying again after a start that failed leads into the app', 1, async () => {
  const { browser, page, errors } = await openBrowser();
  try {
    await page.goto(`${app.url}/?start=fails`);
    await page.getByRole('button', { name: 'Try again' }).click();
    await page.locator('#page[aria-busy=false] h2').first().waitFor();
    assert.equal(await heading(page).textContent(), 'Genshin Impact');
    assert.deepEqual(errors, []);
  } finally { await browser.close(); }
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

check('one message stands above the page, the most urgent one, and the others wait behind it', {
  width: 1280, height: 720, query: '?upgraded=120',
  mock: () => { window.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'failed', error: { code: 'auth_expired', message: 'The sign-in in the history link has ended.' } }) }; }
}, async (page) => {
  await message(page, 'doubled pulls from a Paimon.moe file').waitFor();
  assert.equal(await page.getByRole('button', { name: /more/ }).count(), 0);
  await page.keyboard.press('Control+r');
  await message(page, 'Genshin could not be refreshed').waitFor();
  await page.evaluate(async () => {
    window.__wishtoryMock.get_pity = () => { throw { code: 'database', message: 'The history file is damaged.' }; };
    await (await import('/src/lib/state/index.ts')).library.reload();
  });
  const first = message(page, 'What you see is from before the last change');
  await first.waitFor();
  assert.equal(await page.getByRole('group').count(), 1);
  const before = await pageTop(page);

  const more = page.getByRole('button', { name: '2 more messages' });
  await more.click();
  const others = page.locator('#more-messages');
  assert.deepEqual(await others.getByRole('group').locator('b').allInnerTexts(), ['Genshin could not be refreshed: the sign-in has ended', '120 doubled pulls from a Paimon.moe file were removed']);
  assert.equal(await pageTop(page), before, 'the page stays where it is');
  await others.evaluate((e) => Promise.all(e.getAnimations().map((a) => a.finished)));
  const [over, under] = [await others.boundingBox(), await first.boundingBox()];
  assert.ok(Math.abs(over.x - under.x) < 1 && Math.abs(over.width - under.width) < 1 && over.y >= under.y + under.height, 'below the first and as wide');
  const rows = await page.locator('main [data-message]').evaluateAll((all) => all.map((row) => {
    const middle = (e) => { const r = e.getBoundingClientRect(); return (r.top + r.bottom) / 2; }, [title, text] = ['b', 'b + *'].map((s) => row.querySelector(s));
    return { sign: middle(row.querySelector('svg')) - middle(title), under: text.getBoundingClientRect().top >= title.getBoundingClientRect().bottom - 1, buttons: Math.round(row.querySelector('.actions').getBoundingClientRect().left), corner: row.closest('[popover]') ? getComputedStyle(row).borderRadius : '0px' };
  }));
  assert.equal(new Set(rows.map((r) => r.buttons)).size, 1, 'the buttons of all rows begin at one place');
  for (const row of rows) assert.deepEqual([Math.abs(row.sign) <= 1, row.under, row.corner], [true, true, '0px'], JSON.stringify(row));
  await page.keyboard.press('Escape');
  await others.waitFor({ state: 'hidden' });
  assert.equal(await more.evaluate((e) => document.activeElement === e), true);
});

checkSizes('a message in our own words has a line for what happened and one for what to do, in every game', {
  sizes: SIZES.filter(([width]) => width >= 1280), query: '?upgraded=12345',
  act: async (page, size) => {
    const codes = ['auth_expired', 'history_page_not_opened', 'game_not_found', 'network', 'rate_limited', 'invalid_url'];
    for (const game of ['genshin', 'star_rail', 'zenless']) for (const code of [null, ...codes]) {
      await page.evaluate(async ([game, code]) => {
        const { refresh } = await import('/src/lib/state/index.ts');
        refresh.state = code ? { phase: 'failed', game, error: { code, message: 'Words of the core.' } } : { phase: 'done', game, summary: { game, uid: '1', fetched: 0, added: 0, repeats_removed: 12_345, warning: null, highlights: [] } };
        await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
      }, [game, code]);
      const { high, lines } = await page.locator('main [data-message]').first().evaluate((e) => ({ high: e.getBoundingClientRect().height / parseFloat(getComputedStyle(document.documentElement).fontSize) * 16, lines: ['b', 'b + *'].map((s) => { const words = e.querySelector(s), range = document.createRange(); range.selectNodeContents(words); return new Set([...range.getClientRects()].map((r) => Math.round(r.bottom / 4))).size; }) }));
      assert.ok(high <= 56.5 && lines.join() === '1,1', `${game}, ${code} at ${size}: ${high} high, ${lines} lines`);
    }
  }
});

check('a refresh that runs can always be stopped, whatever else there is to say', { ...troubled, query: '?upgraded=120&slow=1' }, async (page) => {
  await message(page, 'could not be loaded').waitFor();
  await page.evaluate(() => { delete window.__wishtoryMock.refresh_from_game; });
  await page.keyboard.press('Control+r');
  await page.keyboard.press('Control+,'); // on the app's own pages too
  await page.locator('header .reading b').waitFor();
  await page.getByRole('button', { name: 'Cancel refresh' }).click();
  await page.getByText(/^Genshin: Refresh stopped|^Refresh stopped/).waitFor({ timeout: 5000 });
});

check('the list of the other messages stays under the first one, also when that one changes', { ...troubled, width: 640, height: 720 }, async (page) => {
  await page.keyboard.press('Control+r');
  const more = page.getByRole('button', { name: /more message/ }), others = page.locator('#more-messages');
  await more.click();
  await others.waitFor();
  const gap = () => page.evaluate(() => Math.round(document.querySelector('#more-messages').getBoundingClientRect().top - document.querySelector('main [data-message]').getBoundingClientRect().bottom));
  await becomes(gap, 4);
  const change = (words) => page.evaluate(async (words) => { // what is said first becomes much longer, then something else comes first
    const { library } = await import('/src/lib/state/index.ts');
    window.__wishtoryMock.get_pity = words ? () => { throw { code: 'database', message: words }; } : undefined;
    await library.reload();
  }, words);
  await change('The history file is damaged, and this is a long way of saying so that needs several lines in a window like this one, whatever its face.');
  await becomes(gap, 4);
  await change(''); // the figures can be read again, and the failed refresh comes first
  await message(page, 'could not be refreshed').waitFor();
  await becomes(gap, 4);
  assert.equal(await others.isVisible(), true);
  await others.getByRole('button', { name: 'Close this message' }).focus();
  await page.keyboard.press('Escape');
  await becomes(() => more.evaluate((e) => document.activeElement === e), true);
});

check('the button for the other messages says open only while they are', troubled, async (page) => {
  await page.keyboard.press('Control+r');
  const more = page.getByRole('button', { name: /more message/ });
  await more.click();
  await becomes(() => more.getAttribute('aria-expanded'), 'true');
  await page.evaluate(async () => { // all but one settle while their list is open
    const { refresh, startup } = await import('/src/lib/state/index.ts');
    refresh.dismiss(); startup.upgrade = null;
  });
  await becomes(() => more.count(), 0);
  await page.keyboard.press('Control+r'); // another one comes, one that somebody asked for
  await becomes(() => more.getAttribute('aria-expanded'), 'false');
});

check('a dialog opened from the list of messages gives focus to what is still there', troubled, async (page) => {
  await page.keyboard.press('Control+r');
  const more = page.getByRole('button', { name: '2 more messages' });
  await more.click();
  await page.locator('#more-messages').getByRole('button', { name: 'Use a history link' }).click();
  await page.getByRole('dialog').waitFor();
  await page.keyboard.press('Escape');
  await becomes(() => page.getByRole('dialog').count(), 0);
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
  await becomes(now, '120 doubled pulls from a Paimon.moe file were removed');
  await page.keyboard.press('Enter'); // a key that is still held closes nothing that was not read
  assert.equal(await others.getByRole('group').count(), 1);
  await others.getByRole('button', { name: 'Close this message' }).focus();
  await page.keyboard.press('Enter');
  await becomes(now, 'This account’s pulls could not be loaded');
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await page.getByRole('button', { name: 'Try again' }).focus();
  await page.keyboard.press('Enter');
  await becomes(now, 'page');

  await say(page, ['error', 'First'], ['error', 'Second']);
  await message(page, 'Second').getByRole('button', { name: 'Close this message' }).focus();
  await page.keyboard.press('Enter');
  await becomes(now, 'First');
  await message(page, 'First').getByRole('button', { name: 'Close this message' }).focus();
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
  const notice = message(page, '120 doubled pulls from a Paimon.moe file were removed');
  await notice.waitFor();
  assert.match(await notice.innerText(), /Totals and pity may have changed\. A safety copy is kept\./);
  assert.deepEqual(await notice.getByRole('button').evaluateAll((all) => all.map((b) => b.ariaLabel ?? b.textContent.trim())), ['Show the safety copy', 'Close this message']);
  await page.keyboard.press('Control+,'); // it stands above every page
  await notice.getByRole('button', { name: 'Show the safety copy' }).click();
  await becomes(() => calls(page, 'open_safety_folder'), 1);
  await page.evaluate(() => { window.__wishtoryMock = { dismiss_upgrade_notice: () => { throw { code: 'database', message: 'The history could not be written.' }; } }; });
  await notice.getByRole('button', { name: 'Close this message' }).click();
  await page.getByText('The history could not be written.').waitFor();
  assert.equal(await notice.count(), 1, 'it stays until that is saved');
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await notice.getByRole('button', { name: 'Close this message' }).click();
  await becomes(() => notice.count(), 0);
  assert.equal(await calls(page, 'dismiss_upgrade_notice'), 2);
  await becomes(() => standing(page), []); // it worked, so nobody has to close its error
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
  await message(page, '12 doubled pulls from a file were removed').waitFor();
  await page.getByText('10 new pulls saved.').waitFor();
});

check('nobody is kept from their history by banners that cannot be read', {
  query: '?gallery', mock: () => { window.__wishtoryMock = { get_banners: () => { throw { code: 'other', message: 'The banner list is damaged.' }; }, get_catalog_status: () => { throw { code: 'other', message: 'No status.' }; } }; }
}, async (page) => {
  const alert = message(page, 'The banners could not be loaded');
  await alert.getByText('Your pulls are safe. The banner list is damaged.').waitFor();
  await page.locator('[data-pity]').waitFor();
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await alert.getByRole('button', { name: 'Try again' }).click();
  await becomes(() => alert.count(), 0);
  await page.getByText(/ left$/).first().waitFor();
});

check('banners that cannot be loaded are said whenever that comes out, and on every page until they are there', {
  mock: () => {
    window.__late = 30;
    window.__wishtoryMock = { get_banners: async (_, real) => { await new Promise((done) => { setTimeout(done, window.__late); }); if (window.__late) throw { code: 'network', message: 'No answer.' }; return real(); } };
    // Whether it stands there, at every frame since `__stood` was emptied.
    const look = () => { (window.__stood ??= []).push(document.querySelector('[data-messages]')?.textContent.includes('The banners could not be loaded') ?? false); requestAnimationFrame(look); };
    requestAnimationFrame(look);
  }
}, async (page) => {
  const said = message(page, 'The banners could not be loaded');
  await said.waitFor();
  for (const late of [150, 600]) {
    await page.evaluate((late) => sessionStorage.setItem('late', late), late);
    await page.addInitScript(() => { window.__late = Number(sessionStorage.getItem('late')); });
    await page.reload();
    await said.waitFor({ timeout: 5000 }).catch(() => assert.fail(`never said when it comes out after ${late} ms`));
    await said.getByRole('button', { name: 'Try again' }).waitFor();
  }
  assert.doesNotMatch(await page.getByRole('button', { name: /^Open settings/ }).getAttribute('aria-label'), /banners/, 'it is not news that waits');
  // Every page asks again, and that fails later than the page is there.
  const stays = async (what, act) => {
    const asked = await calls(page, 'get_banners');
    await page.evaluate(() => { window.__stood = []; });
    await act();
    await becomes(async () => (await calls(page, 'get_banners')) > asked, true);
    await page.waitForTimeout(800);
    assert.deepEqual([...new Set(await page.evaluate(() => window.__stood))], [true], `it stands all the time, ${what}`);
  };
  await stays('on History', () => tab(page, 'History').click());
  await stays('back on Overview', () => tab(page, 'Overview').click());
  await stays('while it is tried again', () => said.getByRole('button', { name: 'Try again' }).click());
  await stays('in another game', () => page.keyboard.press('Control+2'));
  await page.evaluate(() => { window.__late = 0; });
  await tab(page, 'History').click();
  await becomes(() => said.count(), 0);
});

for (const late of [100, 400]) check(`a load of banners that failed unseen is not told while the next one is on its way, and that one works after ${late} ms`, {
  mock: `window.__wishtoryMock = { get_banners: async ({ game, timezone }, real) => {
    const again = (window.__asked ??= new Set()).has(game + timezone);
    window.__asked.add(game + timezone);
    if (game === 'star_rail' && !again) { await new Promise((done) => { setTimeout(done, 50); }); window.__failed = true; throw { code: 'other', message: 'The banner list is busy.' }; } // the last one of the start
    if (window.__failed) await new Promise((done) => { setTimeout(done, ${late}); });
    return real();
  } };`
}, async (page) => {
  await becomes(() => page.evaluate(() => window.__failed), true);
  await page.waitForTimeout(100);
  await page.evaluate(async () => {
    const { catalog } = await import('/src/lib/state/index.ts');
    const look = () => { (window.__told ??= []).push([document.querySelector('[data-messages]').textContent.trim(), catalog.error?.message ?? ''].join('')); requestAnimationFrame(look); };
    look();
  });
  const quiet = async (what, act) => {
    const asked = await calls(page, 'get_banners');
    await page.evaluate(() => { window.__told = []; });
    await act();
    await becomes(async () => (await calls(page, 'get_banners')) > asked, true);
    await becomes(() => page.evaluate(async () => (await import('/src/lib/state/index.ts')).catalog.running !== null), true);
    await page.waitForTimeout(100);
    assert.deepEqual([...new Set(await page.evaluate(() => window.__told))], [''], what);
  };
  await quiet('an account on another server, where nothing has failed', () => page.evaluate(async () => (await import('/src/lib/state/index.ts')).session.pickAccount('700246813')));
  await quiet('the game whose load ahead has failed', () => page.keyboard.press('Control+2'));
});

check('a history that cannot be read says so, and can be tried again', {
  query: '?gallery', mock: () => { window.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The history file is damaged.' }; } }; }
}, async (page) => {
  await message(page, 'The history file is damaged.').waitFor();
  await page.getByRole('button', { name: 'Copy error details' }).first().click();
  await becomes(async () => (await page.getByRole('tooltip').allInnerTexts()).join(), 'Copied');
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
  await becomes(look, { game: 'genshin', mode: 'dark', motion: 'less' });
  await page.keyboard.press('Control+2');
  await becomes(look, { game: 'star_rail', mode: 'dark', motion: 'less' });
});

check('theme, brightness and animations change at once and are kept', { store: { 'wishtory.page': 'settings' } }, async (page) => {
  const background = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const dark = await background();
  await page.getByText('Light', { exact: true }).click();
  await becomes(() => page.evaluate(() => document.documentElement.dataset.mode), 'light');
  assert.notEqual(await background(), dark);
  const light = await background();
  await page.getByRole('radio', { name: 'Ocean' }).check({ force: true });
  assert.notEqual(await background(), light);
  await page.getByRole('switch', { name: 'Show animations' }).press('Space');
  await becomes(() => page.evaluate(() => document.documentElement.dataset.motion), 'off');
  const chosen = await background();
  await page.reload();
  await becomes(background, chosen);
  assert.equal(await page.evaluate(() => document.documentElement.dataset.motion), 'off');
});

/** Everything that opens: what it is, where to click to open and to close it, and what says that it is closed. */
const OPENERS = {
  'a menu': { what: '[role=menu]', open: '#menu-button', close: '#menu-button', shut: '#menu-button[aria-expanded=false]' },
  'the other messages': { what: '#more-messages', open: '.strips [popovertarget]', close: '.strips [popovertarget]', shut: '.strips [popovertarget][aria-expanded=false]' },
  '"Why?"': { what: '.answer', open: '.ask', close: '.ask', shut: '.ask[aria-expanded=false]' },
  'a dialog': { what: 'dialog', open: '#dialog-button', close: [20, 500], shut: 'body:not(:has(dialog[open]))' },
  'the side panel': { what: 'aside', open: '#details-button', close: '#details-button', shut: '#details-button[aria-expanded=false]' },
  'a tooltip': { what: '[role=tooltip]', over: '#page .icon-button', close: '#page .icon-button', shut: 'body' },
  'a message': { what: '.toasts [data-message]', open: '#note-button', close: '.toasts [data-message] [aria-label="Close this message"]', shut: 'body' }
};
check('everything that opens closes again halfway with a click, and turns round from where it is', {
  query: '?gallery&upgraded=120', width: 1280, height: 900,
  mock: () => { window.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'failed', error: { code: 'auth_expired', message: 'x' } }) }; }
}, async (page) => {
  await page.keyboard.press('Control+r');
  await page.getByRole('button', { name: '1 more message' }).waitFor();
  await page.evaluate(async () => (await import('/src/lib/state/index.ts')).session.pickAccount('700246813'));
  await page.getByRole('tab', { name: /Weapon Event Wish.*Not known yet/ }).click();
  await page.locator('.ask').first().waitFor();
  // So slow that a step on its way can be looked at. What counts here is where a movement is, and not when.
  await page.addStyleTag({ content: ':root { --instant: 30s !important; --quick: 30s !important; --calm: 30s !important; }' });
  /** Points at the middle of something, as a person does: nothing waits here until it stands still. */
  const point = async (where) => {
    if (Array.isArray(where)) return where;
    await page.locator(where).first().evaluate((e) => e.scrollIntoView({ block: 'center' }));
    return page.locator(where).first().evaluate((e) => { const { x, y, width, height } = e.getBoundingClientRect(); return [x + width / 2, y + height / 2]; });
  };
  const click = async (where) => page.mouse.click(...await point(where));
  /** How far it is: every number of its looks, from what is seen of it to where it is cut. */
  const seen = (what) => page.evaluate((what) => {
    const e = document.querySelector(what);
    if (!e?.checkVisibility()) return null;
    const { opacity, scale, translate, clipPath } = getComputedStyle(e), numbers = (words) => (words.match(/-?[\d.]+/g) ?? []).map(Number);
    return { opacity: Number(opacity), scale: numbers(scale)[0] ?? 1, translate: numbers(translate), clip: numbers(clipPath) };
  }, what);
  const near = (a, b, what) => {
    assert.ok(a && b, `${what}: it is not there to be seen: ${JSON.stringify([a, b])}`);
    assert.ok(Math.abs(a.opacity - b.opacity) < 0.15 && Math.abs(a.scale - b.scale) < 0.01, `${what}: ${JSON.stringify([a, b])}`);
    for (const key of ['translate', 'clip']) for (const [i, one] of a[key].entries()) assert.ok(Math.abs(one - (b[key][i] ?? 0)) < 0.35 * Math.max(8, ...a[key].map(Math.abs)), `${what}: ${JSON.stringify([a, b])}`);
  };
  for (const [name, { what, open, over, close, shut }] of Object.entries(OPENERS)) {
    if (over) { await page.mouse.move(...await point(over)); await page.locator(what).waitFor({ state: 'attached' }); } else await click(open);
    await page.waitForFunction((what) => { const e = document.querySelector(what); return e?.checkVisibility() && Number(getComputedStyle(e).opacity) > 0.3; }, what).catch(() => assert.fail(`${name}: it does not open`));
    const before = await seen(what);
    assert.ok(before.opacity < 0.97, `${name}: it is on its way: ${JSON.stringify(before)}`);
    await click(close);
    near(before, await seen(what), `${name}, closed halfway`);
    // Closed for everybody long before it is out of sight.
    await becomes(async () => (await page.locator(shut).count()) > 0, true);
    await becomes(() => page.getByRole('menu').or(page.getByRole('alertdialog')).or(page.getByRole('complementary')).or(page.getByRole('tooltip')).or(page.locator('.toasts [data-message]:not([inert])')).count(), 0);
    assert.equal(await page.evaluate((what) => { const { x, y, width, height } = document.querySelector(what).getBoundingClientRect(); return document.elementFromPoint(x + width / 2, y + height / 2)?.closest(what) ?? null; }, what), null, `${name}: the next click goes through it`);
    if (open && name !== 'a message') { // and it can be opened again on its way out
      await page.waitForTimeout(400);
      const leaving = await seen(what);
      assert.ok(leaving && leaving.opacity < before.opacity, `${name}: it is leaving, and still seen: ${JSON.stringify([before, leaving])}`);
      await click(open);
      near(leaving, await seen(what), `${name}, opened again`);
      await click(close);
    }
    await page.waitForFunction((what) => { // nobody waits half a minute for it to have left
      for (const one of document.getAnimations()) if (one.effect.target?.closest('.opens')) one.finish();
      return !document.querySelector(what)?.checkVisibility();
    }, what).catch(() => assert.fail(`${name}: it never leaves`));
  }
});

check('a list comes out of its button for the pointer, is simply there for a key, only fades with less motion, and does neither with animations off', { prefs: { motion: true } }, async (page) => {
  const button = page.getByRole('button', { name: 'Lumine' });
  // Slowed down, or on a busy PC the movement is over before it is looked at. How long it is meant to take stays the same.
  const speed = await page.context().newCDPSession(page);
  await speed.send('Animation.enable');
  await speed.send('Animation.setPlaybackRate', { playbackRate: 0.01 });
  /** What of the list is on its way, and how long that takes at most. */
  const moves = async (open) => {
    await open();
    await page.getByRole('menu').waitFor();
    const now = await page.getByRole('menu').evaluate((e) => e.getAnimations().filter((a) => a.playState === 'running').map((a) => [a.transitionProperty, a.effect.getTiming().duration]));
    await page.keyboard.press('Escape');
    assert.equal(await page.getByRole('menu').count(), 0);
    return Object.fromEntries(now.filter(([what]) => what !== 'display' && what !== 'overlay'));
  };
  const click = () => button.evaluate((e) => { e.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); e.click(); });
  assert.deepEqual(await moves(click), { opacity: 150, scale: 150 });
  assert.deepEqual(await moves(async () => { await button.focus(); await page.keyboard.press('ArrowDown'); }), {});
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await becomes(() => page.evaluate(() => document.documentElement.dataset.motion), 'less');
  assert.deepEqual(await moves(click), { opacity: 150 });
  await page.evaluate(async () => { (await import('/src/lib/state/index.ts')).prefs.motion = false; });
  await becomes(() => page.evaluate(() => document.documentElement.dataset.motion), 'off');
  assert.deepEqual(await moves(click), {});
});

check('with animations off nothing moves, not even the shade behind a dialog', { prefs: { motion: false } }, async (page) => {
  await page.getByRole('button', { name: 'Lumine' }).click();
  await page.getByRole('menuitem', { name: 'Use a history link' }).click();
  await page.getByRole('dialog').waitFor();
  const lasting = await page.evaluate(() => ['', '::before', '::backdrop'].map((part) => getComputedStyle(document.querySelector('dialog[open]'), part)).flatMap((s) => [s.animationDuration, s.transitionDuration]));
  assert.deepEqual([...new Set(lasting)], ['0s']);
});

check('the shade behind a dialog is there in an engine that hands it no tokens', {}, async (page) => {
  await page.evaluate(() => document.documentElement.style.setProperty('--shade', 'initial')); // what an older WebKitGTK sees
  await page.getByRole('button', { name: 'Lumine' }).click();
  await page.getByRole('menuitem', { name: 'Use a history link' }).click();
  await page.getByRole('dialog').waitFor();
  assert.equal(await page.evaluate(() => getComputedStyle(document.querySelector('dialog[open]'), '::backdrop').backgroundColor), 'rgba(0, 0, 0, 0.6)');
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

const transfer = { store: { 'wishtory.page': 'transfer' } };
const chooseFile = (page) => page.getByRole('button', { name: 'Choose a file' }).click({ timeout: 4000 });

check('file import survives navigation, cancellation keeps the result, and retry reloads the library', {
  ...transfer, query: '?slow=1', still: true
}, async (page) => {
  const before = await calls(page, 'list_accounts');
  await chooseFile(page);
  const added = page.getByText('120 pulls added', { exact: true });
  await added.waitFor();
  await becomes(() => calls(page, 'list_accounts'), before + 1);
  await chooseFile(page);
  const cancel = page.getByRole('button', { name: 'Cancel', exact: true });
  await cancel.waitFor();
  await tab(page, 'Accounts').click();
  await page.getByRole('heading', { name: 'Accounts', exact: true }).waitFor();
  await tab(page, 'Import and export').click();
  await page.getByText(/60 rows read/).waitFor({ timeout: 2500 });
  await cancel.click({ timeout: 1500 });
  await page.locator('#page p').filter({ hasText: 'Import cancelled' }).waitFor();
  assert.equal(await calls(page, 'list_accounts'), before + 1);
  assert.equal(await added.isVisible(), true);
  await chooseFile(page);
  await tab(page, 'Accounts').click();
  await becomes(() => calls(page, 'list_accounts'), before + 2);
  await tab(page, 'Import and export').click();
  await added.waitFor();
  assert.equal(await calls(page, 'import_with_progress'), 3);
});

check('file import explains a failure and shows what actually saved after a late cancel', {
  ...transfer, mock: () => {
    let attempt = 0;
    window.__wishtoryMock = {
      import_with_progress: ({ onProgress }) => {
        if (++attempt === 1) throw { code: 'format', message: 'This file is damaged or was cut off. Nothing was changed. Export it again from the other app.' };
        if (attempt === 3) return null; // dismissed the picker
        onProgress.onmessage({ id: 7, kind: 'reading', bytes: 8192, rows: 0 });
        return new Promise(resolve => {
          window.saving = () => onProgress.onmessage({ id: 7, kind: 'saving', rows: 1 });
          window.saved = () => resolve({ format: 'SRGF', accounts: 1, added: 1, skipped: 0, warnings: [], safety_copy_id: 'copy' });
        });
      },
      cancel_import: () => { window.saving(); return false; }
    };
  }
}, async (page) => {
  await chooseFile(page);
  assert.equal(await page.getByRole('alert').innerText(), 'This file is damaged or was cut off. Nothing was changed. Export it again from the other app.');
  await page.getByRole('button', { name: 'Try again' }).click();
  await page.getByText(/8 KB read/).waitFor();
  const cancel = page.getByRole('button', { name: 'Cancel', exact: true });
  await cancel.click();
  await page.getByRole('button', { name: 'Saving pulls' }).waitFor();
  assert.equal(await cancel.count(), 0);
  await page.evaluate(() => window.saved());
  await page.getByText('1 pull added', { exact: true }).waitFor();
  await chooseFile(page);
  await becomes(() => calls(page, 'import_with_progress'), 3);
  await page.getByRole('button', { name: 'Choose a file', disabled: false }).waitFor();
  assert.equal(await page.getByText('1 pull added', { exact: true }).isVisible(), true);
  assert.equal(await page.locator('#page').getByRole('status').innerText(), '');
});

check('file import distinguishes an empty history from a repeat', {
  ...transfer, mock: () => {
    const empty = { format: 'UIGF', accounts: 0, added: 0, skipped: 0, safety_copy_id: null,
      warnings: ['This file has no pulls. Check the account and date range in the other app, then export again.'] };
    const files = [empty, { ...empty, accounts: 1, warnings: [] }];
    window.__wishtoryMock = { import_with_progress: () => files.shift() };
  }
}, async (page) => {
  const panel = page.getByRole('region', { name: 'Bring your history in' });
  await chooseFile(page);
  const result = panel.getByRole('group');
  const empty = await result.innerText();
  assert.doesNotMatch(empty, /already saved/);
  assert.equal(empty.match(/no pulls/gi)?.length, 1);
  assert.match(empty, /Check the account and date range.*export again/);
  assert.match(await panel.getByRole('status').innerText(), /no pulls/i);
  await chooseFile(page);
  await result.getByText('Every pull in the file was already saved.').waitFor();
  assert.doesNotMatch(await result.innerText(), /no pulls|export again/i);
});

check('file import explains a change with no additions even when a list was skipped', {
  ...transfer, mock: () => {
    window.__wishtoryMock = { import_with_progress: () => ({
      format: 'Paimon.moe', accounts: 1, added: 0, skipped: 1, safety_copy_id: 'copy',
      warnings: ['1 pull of UID 800000001 left out: the Paimon.moe backup repeats the same wish list under another account name.']
    }) };
  }
}, async (page) => {
  await chooseFile(page);
  const panel = page.getByRole('region', { name: 'Bring your history in' });
  const result = await panel.getByRole('group').innerText();
  assert.match(result, /updated/i);
  assert.match(result, /1 pull was left out/);
  assert.match(result, /repeats the same wish list/);
  assert.match(await panel.getByRole('status').innerText(), /updated/i);
});

check('file import shows untrusted warnings as text in the smallest window', {
  ...transfer, width: 640, height: 480, mock: () => {
    window.__wishtoryMock = { import_with_progress: () => ({
      format: 'UIGF', accounts: 0, added: 0, skipped: 2, safety_copy_id: null,
      warnings: ['<img src=x onerror=…>', 'W'.repeat(160), 'سيف التجربة 123', '2 pulls had no time.']
    }) };
  }
}, async (page) => {
  await chooseFile(page);
  const panel = page.getByRole('region', { name: 'Bring your history in' });
  await panel.getByText('2 pulls were left out.', { exact: true }).waitFor();
  assert.deepEqual(await panel.getByRole('listitem').allTextContents(), ['<img src=x onerror=…>', 'W'.repeat(160), 'سيف التجربة 123', '2 pulls had no time.']);
  assert.equal(await panel.locator('img').count(), 0);
  assert.equal(await panel.getByText('سيف التجربة 123').evaluate(e => getComputedStyle(e).direction), 'rtl');
  assert.equal(await panel.getByText('2 pulls had no time.').evaluate(e => getComputedStyle(e).direction), 'ltr');
  assert.equal(await page.locator('#page').evaluate(e => e.scrollWidth <= e.clientWidth), true);
  assert.doesNotMatch(await panel.getByRole('status').innerText(), /WWW|onerror/);
  await panel.getByRole('button', { name: 'Choose a file' }).click();
  await becomes(() => calls(page, 'import_with_progress'), 2);
});

check('file import keeps long lists of warnings manageable', {
  ...transfer, width: 640, height: 480, mock: () => {
    window.__wishtoryMock = { import_with_progress: () => ({
      format: 'UIGF', accounts: 25, added: 25, skipped: 0, safety_copy_id: 'copy',
      warnings: Array.from({ length: 25 }, (_, i) => `Missing rarity for item ${i + 1}.`)
    }) };
  }
}, async (page) => {
  await chooseFile(page);
  const list = page.locator('#page').getByRole('listitem');
  await list.first().waitFor();
  assert.ok(await list.count() < 25);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter');
  assert.equal(await list.last().textContent(), 'Missing rarity for item 25.');
  const pagerFocus = () => page.locator('#page button:focus-visible').getAttribute('aria-label', { timeout: 1000 });
  assert.equal(await pagerFocus(), 'Previous warnings');
  await page.keyboard.press('Enter');
  assert.equal(await list.first().textContent(), 'Missing rarity for item 11.');
  await page.keyboard.press('Enter');
  assert.equal(await list.first().textContent(), 'Missing rarity for item 1.');
  assert.equal(await pagerFocus(), 'Next warnings');
});

await finish();
