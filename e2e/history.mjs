// Run on the isolated browser mock with the project's harness.
import assert from 'node:assert/strict';
import { startApp, openBrowser, misfits, sleep } from './harness.mjs';

const cases = [];
const check = (name, run, options = {}) => cases.push({ name, run, options });
const list = (page) => page.getByRole('list', { name: 'Pulls' });
const find = (page) => page.getByRole('searchbox');
const button = (page, name) => page.getByRole('button', { name, exact: true });
const shoot = (page, name) => page.screenshot({ path: 'e2e/out/history/' + name + '.png' });
const gotoEnd = async (page) => {
  await list(page).focus();
  await page.keyboard.press('End');
  await sleep(200);
};

check('filter and return', async (page) => {
  await list(page).waitFor();
  await page.keyboard.press('Control+f');
  await page.keyboard.type('a');
  await list(page).focus();
  await page.keyboard.press('PageDown');
  await page.waitForFunction(() => document.querySelector('.list [role=list]')?.scrollTop > 0);
  await sleep(300);
  const before = await list(page).evaluate((node) => node.scrollTop);
  assert.ok(before > 0);
  await page.keyboard.press('Control+,');
  await page.locator('#page-tab-settings[aria-selected=true]').waitFor();
  await page.keyboard.press('Control+f');
  await page.waitForFunction(() => document.activeElement?.type === 'search');
  assert.equal(await find(page).inputValue(), 'a');
  assert.equal(await list(page).evaluate((node) => node.scrollTop), before);
  await page.keyboard.type('no such item');
  await button(page, 'Clear filters').waitFor();
  await shoot(page, 'nothing');
  assert.match(await page.locator('#page').innerText(), /no such item/);
  await button(page, 'Clear filters').click();
  await list(page).waitFor();
  assert.equal(await page.evaluate(() => window.__wishtoryCalls.filter(({ cmd }) => cmd === 'get_history').length), 1);
});

check('CSV copies the filtered rows', async (page) => {
  await list(page).waitFor();
  await page.evaluate(() => {
    // Capture promise-backed ClipboardItems in the same in-memory clipboard as plain text.
    navigator.clipboard.write = async ([item]) => navigator.clipboard.writeText(await (await item.getType('text/plain')).text());
  });
  await page.getByText('Won or lost', { exact: true }).filter({ visible: true }).click();
  await button(page, 'Copy these pulls as CSV').click();
  await page.getByText(/pulls? copied as CSV/).waitFor();
  const rows = (await page.evaluate(() => navigator.clipboard.readText())).split('\n').slice(1);
  assert.ok(rows.length && rows.every((line) => /,(Won|Lost)$/.test(line)));
});

check('slow answer keeps the tools still', async (page) => {
  await page.waitForFunction(() => !!window.releaseHistory);
  await sleep(160);
  const before = await find(page).boundingBox();
  const outlines = await page.locator('.list .skeleton').count();
  await shoot(page, 'slow');
  await page.evaluate(() => window.releaseHistory());
  await list(page).waitFor();
  assert.deepEqual(await find(page).boundingBox(), before);
  assert.equal(outlines, 10);
}, { width: 1120, query: '?slow=1', init: () => {
  window.__wishtoryMock = { get_history: async (_, real) => {
    await new Promise((resolve) => { window.releaseHistory = resolve; });
    return real();
  } };
} });

check('failed load retries without losing filters', async (page) => {
  await find(page).fill('a');
  await page.getByText('This account’s pulls could not be loaded').waitFor();
  await shoot(page, 'failure');
  assert.equal(await page.locator('.list .skeleton').count(), 0);
  await page.evaluate(() => { delete window.__wishtoryMock.get_history; });
  await button(page, 'Try again').click();
  await list(page).waitFor();
  assert.equal(await find(page).inputValue(), 'a');
}, { init: () => { window.__wishtoryMock = { get_history: () => { throw { code: 'database', message: 'The file is busy.' }; } }; } });

for (const [name, query, title] of [['empty', '?pulls=0', /Lumine.*no saved pulls/], ['no account', '?accounts=0', /No pulls yet/]]) {
  check(name, async (page) => {
    await page.getByRole('heading', { name: title }).waitFor();
    await button(page, 'Refresh from Genshin').waitFor();
    await shoot(page, name);
  }, { query, width: 640, height: 480 });
}

check('wide summary and count', async (page) => {
  await list(page).waitFor();
  await shoot(page, 'wide');
  const text = await page.locator('#page').innerText(), summary = page.locator('.summary'), sum = await summary.innerText();
  assert.match(sum, /5★ in 50,000 pulls/); // also the 3★, which are hidden
  assert.match(sum, /on average/);
  assert.match(sum, /of [\d,]+ won/);
  assert.match(text, /since the last 4★/);
  await page.getByText('Won or lost', { exact: true }).filter({ visible: true }).click();
  assert.match(await page.getByRole('status').first().innerText(), /of 50,000 pulls/);
  assert.equal(await summary.innerText(), sum);
}, { width: 2560, height: 1440, query: '?pulls=50000' });

check('possible repeats and unknown ranks', async (page) => {
  await list(page).waitFor();
  await shoot(page, 'uncertain');
  const text = await list(page).innerText();
  assert.match(text, /Possible repeat/);
  assert.match(text, /Rarity unknown/);
  assert.match(text, /took at least 11 pulls/);
  assert.match(text, /12:01/);
}, { width: 640, height: 480, prefs: { historyRank: 'all' }, init: () => {
  window.__wishtoryMock = { get_history: () => ({
    id: ['a', 'b', 'c'], time: ['2026-01-01 12:01:00', '2026-01-01 12:00:00', '2026-01-01 12:00:00'],
    item: [0, 1, 2], banner: [0, 0, 0], pity: [11, null, null], outcome: [null, null, null],
    pity_at_least: [0], maybe_twice: [2], holes: [], starts_late: [], banners: [{ pool: 'character', pool_label: 'Character', name: null }],
    items: ['Bennett', 'A new item', 'Furina'].map((name, i) => ({
      name, item_id: '', rank: [4, 3, 5][i], rank_is_known: i !== 1, kind: 'character'
    }))
  }) };
} });

// A doubtful pull of every rank and one nobody knows the rarity of: the words that say so stand whole in their row.
for (const width of [960, 1440]) check(`why a pull is not counted is read whole at ${width}`, async (page) => {
  await list(page).waitFor();
  await sleep(300);
  await shoot(page, `doubtful-${width}`);
  const rows = await list(page).evaluate((box) => [...box.querySelectorAll('.window > [role=listitem]:not([hidden])')].flatMap((row) => {
    const said = [...row.querySelectorAll('.pull span')].find((span) => /^(Possible repeat|Rarity unknown)/.test(span.textContent));
    if (!said) return [];
    const words = document.createRange();
    words.selectNodeContents(said);
    const text = words.getBoundingClientRect(), place = row.getBoundingClientRect();
    return [{ high: Math.round(place.height / parseFloat(getComputedStyle(document.documentElement).fontSize) * 100) / 100, cut: text.top < place.top - 0.5 || text.bottom > place.bottom + 0.5 }];
  }));
  assert.deepEqual(rows, Array(4).fill({ high: 3.25, cut: false }));
}, { width, height: width < 1000 ? 1008 : 900, prefs: { historyRank: 'all' }, init: () => {
  window.__wishtoryMock = { get_history: () => ({
    id: ['a', 'b', 'c', 'd'], time: ['2026-01-04 12:00:00', '2026-01-03 12:00:00', '2026-01-02 12:00:00', '2026-01-01 12:00:00'],
    item: [0, 1, 2, 3], banner: [0, 0, 0, 0], pity: [null, null, 70, null], outcome: [null, null, 'win', null],
    pity_at_least: [], maybe_twice: [0, 1, 2], holes: [], starts_late: [], banners: [{ pool: 'character', pool_label: 'Character', name: null }],
    items: ['White Tassel', 'Bennett', 'Furina', 'A new item'].map((name, i) => ({
      name, item_id: '', rank: [3, 4, 5, 3][i], rank_is_known: i !== 3, kind: 'character'
    }))
  }) };
} });

/** What every row says, without its day, from the top. */
const rowsOf = (page) => list(page).evaluate((box) => [...box.querySelectorAll('.window > [role=listitem]:not([hidden])')]
  .sort((a, b) => a.ariaPosInSet - b.ariaPosInSet).map((row) => (row.querySelector('.missing') ?? row.querySelector('.name') ?? row).textContent.trim()));
const shows = async (page, rows) => {
  for (let i = 0; i < 60 && JSON.stringify(await rowsOf(page)) !== JSON.stringify(rows); i++) await sleep(50);
  assert.deepEqual(await rowsOf(page), rows);
};

const PULLS = [['Hu Tao', 0, '2026-05-02 09:00:00'], ['Homa', 1, '2026-05-01 10:00:00'], ['Bennett', 0, '2026-03-09 12:00:00'], ['Xiangling', 0, '2025-12-30 08:00:00'],
  ['Rust', 1, '2025-12-29 08:00:00'], ['Favonius Lance', 1, '2025-12-29 08:00:00'], ['Fischl', 0, '2025-12-01 08:00:00']];
check('every kind of missing pulls has its line, once and in its place', async (page) => {
  await list(page).waitFor();
  const newest = 'Some Character pulls made after May 2, 2026 are missing here.', range = 'Some Character pulls made between Dec 30, 2025 and Mar 9, 2026 are missing here.';
  const second = 'Some Weapon pulls made on Dec 29, 2025 are missing here.', start = 'Your saved pulls begin here. Earlier pulls may be missing.';
  await shows(page, [newest, 'Hu Tao', 'Homa', range, 'Bennett', 'Xiangling', second, 'Rust', 'Favonius Lance', 'Fischl', start]);
  await shoot(page, 'holes');
  await page.getByRole('radio', { name: /Weapon/ }).check({ force: true });
  await shows(page, ['Homa', second, 'Rust', 'Favonius Lance']);
  await page.getByRole('radio', { name: /Character/ }).check({ force: true });
  await shows(page, [newest, 'Hu Tao', range, 'Bennett', 'Xiangling', 'Fischl', start]);
  // Between the results of a search it would say nothing.
  await find(page).fill('hu tao');
  await shows(page, ['Hu Tao']);
}, { prefs: { historyRank: 'all' }, init: `window.__wishtoryMock = { get_history: () => { const pulls = ${JSON.stringify(PULLS)}; return {
  id: pulls.map((_, i) => String(i)), time: pulls.map((p) => p[2]), item: pulls.map((_, i) => i), banner: pulls.map((p) => p[1]),
  pity: pulls.map(() => 1), outcome: pulls.map(() => null), pity_at_least: [], maybe_twice: [], starts_late: ['character'],
  banners: [{ pool: 'character', pool_label: 'Character', name: null }, { pool: 'weapon', pool_label: 'Weapon', name: null }],
  items: pulls.map(([name]) => ({ name, item_id: '', rank: 4, rank_is_known: true, kind: 'character' })),
  holes: [['character', 'Character', pulls[0][2], null, 0], ['character', 'Character', pulls[3][2], pulls[2][2], 2], ['weapon', 'Weapon', pulls[4][2], pulls[4][2], 4]]
    .map(([pool, pool_label, from, to, before]) => ({ pool, pool_label, from, to, before, rests_on_an_answer: false }))
}; } };` });

// The longest the line can be: the longest name of a pool, two years, and that it takes an answer to know.
for (const width of [640, 1440]) check(`the line that rests on an answer is read whole at ${width}`, async (page) => {
  await list(page).waitFor();
  const line = list(page).getByText(/^Going by your answer about another time, some W-Engine Reverberation pulls made between Dec 20, 2025 and Jan 9, 2026 are missing here\.$/);
  await line.waitFor();
  await sleep(300);
  await shoot(page, `answered-${width}`);
  assert.deepEqual(await line.evaluate((p) => {
    const words = document.createRange();
    words.selectNodeContents(p);
    const text = words.getBoundingClientRect(), row = p.closest('[role=listitem]').getBoundingClientRect();
    return { above: text.top < row.top, below: text.bottom > row.bottom, beyond: text.right > row.right };
  }), { above: false, below: false, beyond: false });
}, { width, height: width < 1000 ? 480 : 900, prefs: { historyRank: 'all' }, init: () => {
  window.__wishtoryMock = { get_history: () => ({
    id: ['a', 'b'], time: ['2026-02-01 12:00:00', '2025-12-01 12:00:00'], item: [0, 0], banner: [0, 0], pity: [null, null], outcome: [null, null],
    pity_at_least: [], maybe_twice: [], starts_late: [], banners: [{ pool: 'character', pool_label: 'Character', name: null }],
    items: [{ name: 'Bennett', item_id: '', rank: 4, rank_is_known: true, kind: 'character' }],
    holes: [{ pool: 'character', pool_label: 'W-Engine Reverberation', from: '2025-12-20 10:00:00', to: '2026-01-09 10:00:00', before: 1, rests_on_an_answer: true }]
  }) };
} });

check('a counter that is a minimum goes back to the line about the missing pulls', async (page) => {
  await list(page).waitFor();
  await page.getByRole('radio', { name: /Exclusive/ }).check({ force: true });
  await list(page).getByText(/^Some Exclusive pulls made .* are missing here\.$/).waitFor();
  const rows = await rowsOf(page), above = rows.findIndex((row) => row.startsWith('Some Exclusive'));
  assert.equal(above, await page.evaluate(async () => (await import('/src/lib/state/index.ts')).library.pity.find((p) => p.pool === 'character').pity));
  assert.equal(rows.filter((row) => row.includes('missing')).length, 1);
  await shoot(page, 'hole-between');
}, { game: 'zenless', prefs: { historyRank: 'all', accountOf: { zenless: '1500864209' } }, height: 1080 });

for (const game of ['genshin', 'star_rail', 'zenless']) check(`every pool and rank can be read in a small window: ${game}`, async (page) => {
  await list(page).waitFor();
  for (const name of ['Pool', 'Show']) assert.deepEqual(await page.getByRole('combobox', { name }).evaluate((select) => {
    const pen = document.createElement('canvas').getContext('2d'), style = getComputedStyle(select);
    pen.font = style.font;
    const room = select.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    return [...select.options].map((o) => o.label).filter((label) => pen.measureText(label).width > room);
  }), []);
}, { game, width: 640, height: 480, query: '?day=2026-09-01' });

check('rows that are used again show what new ones would', async (page) => {
  await list(page).waitFor();
  const shown = () => list(page).evaluate((box) => [...box.querySelectorAll('.window > [role=listitem]:not([hidden])')].map((row) => ({ at: Number(row.ariaPosInSet), text: row.innerText, top: Math.round(row.getBoundingClientRect().top) })));
  const settle = () => sleep(250);
  const go = (to) => list(page).evaluate((box, y) => { box.scrollTop = y; }, to);
  await page.getByText('All', { exact: true }).filter({ visible: true }).click();
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const far = await list(page).evaluate((box) => box.scrollHeight);
  let at = 0;
  for (let i = 0; i < 120; i++) { at = random() < 0.4 ? random() * far : Math.max(0, at + (random() - 0.5) * 900); await go(at); await sleep(i % 5 * 8); }
  await settle();
  const used = await shown();
  assert.deepEqual(used.map((r) => r.at), used.map((_, i) => used[0].at + i));
  await page.keyboard.press('Control+,');
  await page.locator('#page-tab-settings[aria-selected=true]').waitFor();
  await page.keyboard.press('Control+f');
  await list(page).waitFor();
  await settle();
  assert.deepEqual(await shown(), used);
}, { query: '?pulls=50000&day=2026-09-01' });

check('no row runs a transition while the bar is dragged', async (page) => {
  await list(page).waitFor();
  await sleep(300);
  await page.evaluate(() => {
    window.rowRuns = 0;
    document.addEventListener('transitionrun', (e) => { if (e.target.matches('.list .row')) window.rowRuns++; });
  });
  // As the bar is dragged: far at every frame, there and back, so that rows are parked and brought back.
  await list(page).evaluate(async (box) => {
    const frame = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    for (let step = 0; step < 40; step++) { box.scrollTop = step % 2 ? step * 700 : step * 90; await frame(); }
  });
  await sleep(300);
  assert.equal(await page.evaluate(() => window.rowRuns), 0);
}, { still: false });

/** The rows that can be seen, each with what it says and where it stands. */
const sight = (page) => list(page).evaluate((box) => {
  const view = box.getBoundingClientRect(), under = view.top + box.querySelector('.header').offsetHeight;
  return [...box.querySelectorAll('.window > [role=listitem]:not([hidden])')].map((row) => ({ row, at: row.getBoundingClientRect() }))
    .filter(({ at }) => at.bottom > under && at.top < view.bottom).sort((a, b) => a.at.top - b.at.top)
    .map(({ row, at }) => `${Math.round(at.top - view.top)} ${row.innerText.replace(/\s+/g, ' ')}`);
});
/** Loads again, as a refresh does, and says what stood there in every frame of it. */
const reload = async (page) => {
  await page.evaluate(() => {
    const frames = window.frames_ = [], box = document.querySelector('.list [role=list]');
    const look = () => {
      const view = box.getBoundingClientRect(), under = view.top + box.querySelector('.header').offsetHeight;
      frames.push([...box.querySelectorAll('.window > [role=listitem]:not([hidden])')].map((row) => ({ row, at: row.getBoundingClientRect() }))
        .filter(({ at }) => at.bottom > under && at.top < view.bottom).sort((a, b) => a.at.top - b.at.top)
        .map(({ row, at }) => `${Math.round(at.top - view.top)} ${row.innerText.replace(/\s+/g, ' ')}`));
      if (window.frames_ === frames) requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await page.evaluate(async () => (await import('/src/lib/state/index.ts')).library.reload());
  await sleep(200);
  return page.evaluate(() => { const all = window.frames_; window.frames_ = null; return all; });
};
/** Once `window.added` says so, the history comes with that many newer pulls, made on a day of their own. */
const refreshed = { init: () => {
  window.added = 0;
  window.__wishtoryMock = { get_history: async (_, real) => {
    const table = await real(), n = window.added;
    const like = table.item.flatMap((item, i) => (table.items[item].rank > 3 ? [i] : [])).slice(0, n); // ones that are listed
    const first = (column) => [...like.map((i) => column[i]), ...column];
    return n ? { ...table, id: [...like.map((i) => `new ${i}`), ...table.id], time: [...like.map(() => '2027-01-02 12:00:00'), ...table.time],
      item: first(table.item), banner: first(table.banner), pity: first(table.pity), outcome: first(table.outcome),
      pity_at_least: table.pity_at_least.map((i) => i + n), maybe_twice: table.maybe_twice.map((i) => i + n), holes: table.holes.map((h) => ({ ...h, before: h.before + n })) } : table;
  } };
} };

check('a refresh further down leaves the pull in view where it was', async (page) => {
  await list(page).waitFor();
  await list(page).evaluate((box) => { box.scrollTop = 2000; });
  await sleep(300);
  const before = await sight(page);
  await page.evaluate(() => { window.added = 10; });
  const frames = await reload(page);
  assert.ok(frames.length > 3, `${frames.length} frames`);
  for (const frame of frames) assert.deepEqual(frame, before);
  assert.deepEqual(await sight(page), before);
  // The list is longer all the same: the new pulls are above.
  await list(page).evaluate((box) => { box.scrollTop = 0; });
  await list(page).getByText('Jan 2, 2027').first().waitFor();
}, refreshed);

check('a refresh at the very top shows the new pulls', async (page) => {
  await list(page).waitFor();
  await page.evaluate(() => { window.added = 3; });
  await reload(page);
  assert.equal(await list(page).evaluate((box) => box.scrollTop), 0);
  assert.match((await sight(page))[0], /Jan 2, 2027/);
}, refreshed);

const uncounted = { init: () => {
  window.__wishtoryMock = { get_history: async (_, real) => {
    const table = await real(), own = table.banners.length, first = table.id.length - 20;
    const ends = table.pity.map((pity, i) => (i < first ? pity : null)), known = (i) => i < first;
    return { ...table, pity: ends, outcome: table.outcome.map((o, i) => (i < first ? o : null)), pity_at_least: table.pity_at_least.filter(known),
      banners: [...table.banners, { pool: 'beginner', pool_label: "Beginners'", name: null }], banner: table.banner.map((b, i) => (i < first ? b : own)) };
  } };
} };
check('a pool without a counter can be chosen', async (page) => {
  await list(page).waitFor();
  await page.getByRole('radio', { name: /Beginners' Wish/ }).check({ force: true });
  await page.getByText(/of 20 pulls/).waitFor();
  await shoot(page, 'uncounted');
  await find(page).fill('zzz');
  await page.getByText(/from the Beginners' Wish has “zzz”/).waitFor();
}, uncounted);

const late = { prefs: { accountOf: { genshin: '700246813' } } };
check('answer and take back', async (page) => {
  await gotoEnd(page);
  await shoot(page, 'before');
  const answer = button(page, 'I made no pulls in that time');
  await answer.focus();
  await page.keyboard.press('Enter');
  const undo = button(page, 'Take it back');
  await undo.waitFor();
  await shoot(page, 'answered');
  await page.waitForFunction(() => document.activeElement?.textContent.includes('Take it back'));
  await page.keyboard.press('Enter');
  await answer.waitFor();
  await button(page, 'I did').click();
  await undo.waitFor();
  assert.match(await list(page).innerText(), /are missing/);
  assert.equal(await page.evaluate(() => window.__wishtoryCalls.filter(({ cmd }) => cmd === 'answer_gap').length), 3);
}, late);

check('stale answer reloads', async (page) => {
  await gotoEnd(page);
  await button(page, 'I did').click();
  await page.getByText('Something has been saved meanwhile.').waitFor();
  await page.waitForFunction(() => window.__wishtoryCalls.filter(({ cmd }) => cmd === 'get_history').length > 1);
  await shoot(page, 'stale');
  await button(page, 'Close this message').click();
  await button(page, 'I did').click();
  await button(page, 'Take it back').waitFor();
}, { ...late, init: () => { window.__wishtoryMock = { answer_gap: () => {
  delete window.__wishtoryMock.answer_gap;
  throw { code: 'database', message: 'Something has been saved meanwhile.' };
} }; } });

check('an answer stays with its own account', async (page) => {
  await gotoEnd(page);
  await button(page, 'I did').click();
  await page.waitForFunction(() => !!window.refuseAnswer);
  await page.evaluate(async () => {
    const { session } = await import('/src/lib/state/index.ts');
    await session.pickAccount(session.gameAccounts.find((a) => a.nickname === 'Lumine').uid);
  });
  await list(page).waitFor();
  await page.evaluate(() => window.refuseAnswer());
  await page.waitForFunction(() => window.__wishtoryCalls.filter(({ cmd }) => cmd === 'get_history').length >= 3);
  assert.doesNotMatch(await page.locator('body').innerText(), /Old answer|Take it back/);
}, { ...late, init: () => {
  window.__wishtoryMock = { answer_gap: () => new Promise((_, reject) => {
    window.refuseAnswer = () => reject({ code: 'database', message: 'Old answer' });
  }) };
} });

check('gap between pulls', async (page) => {
  await list(page).waitFor();
  for (let step = 0; step < 25 && !await button(page, 'I did').count(); step++) {
    await list(page).evaluate((node) => { node.scrollTop += node.clientHeight; });
    await sleep(40);
  }
  await button(page, 'I did').scrollIntoViewIfNeeded();
  await shoot(page, 'between');
  assert.match(await list(page).innerText(), /between.*and/);
  await button(page, 'I did').click();
  await button(page, 'Take it back').waitFor();
}, { game: 'star_rail', prefs: { accountOf: { star_rail: '600135792' } }, width: 640, height: 480 });

check('a picture that is there is there at once', async (page) => {
  await list(page).waitFor();
  await page.waitForFunction(() => document.querySelectorAll('.list canvas').length > 2);
  await sleep(230);
  const fades = await page.evaluate(() => window.fades);
  assert.ok(fades > 0); // those that waited for it
  // The rows that come now show the same picture, and nothing of it fades.
  await list(page).evaluate(async (box) => {
    for (let i = 1; i <= 6; i++) { box.scrollTop = i * box.clientHeight; await new Promise((done) => setTimeout(done, 100)); }
  });
  assert.equal(await page.evaluate(() => window.fades), fades);
}, { still: false, pictures: async () => { await sleep(120); return true; }, init: () => {
  window.fades = 0;
  document.addEventListener('transitionrun', (e) => {
    if (e.target.matches('.list canvas') && e.propertyName === 'opacity') window.fades++;
  });
  window.__wishtoryMock = { get_history: async (_, real) => {
    const table = await real(), ref = table.items.findIndex((item) => item.rank === 4);
    return { ...table, item: table.item.map(() => ref) };
  } };
} });

/** The pictures of the rows that are drawn: by how many dots each misses those of its place. */
const misses = (page) => list(page).evaluate((box) => [...box.querySelectorAll('.window > [role=listitem]:not([hidden]) .icon')].map((icon) => {
  const canvas = icon.querySelector('canvas');
  if (!canvas) return 'no canvas';
  const { width, height } = canvas.getBoundingClientRect();
  return Math.abs(canvas.width - width * devicePixelRatio) <= 1 && Math.abs(canvas.height - height * devicePixelRatio) <= 1 ? 'fits' : `${canvas.width} dots for ${width}`;
}));
const drawnToFit = async (page) => {
  let all;
  for (let i = 0; i < 60; i++) {
    all = await misses(page);
    if (all.length && all.every((one) => one === 'fits')) return;
    await sleep(50);
  }
  assert.deepEqual(all, all.map(() => 'fits'));
};
check('a small picture has exactly the dots of its place', async (page) => {
  await list(page).waitFor();
  await drawnToFit(page);
  // A larger window makes every place larger. The pictures are drawn again when it rests.
  await page.setViewportSize({ width: 2560, height: 1440 });
  await drawnToFit(page);
  // A row used again for a 5★ has a larger place than before: that is right with the row, without waiting. The first visit
  // to each place makes the copies.
  const visit = (y) => list(page).evaluate(async (box, y) => {
    box.scrollTop = y;
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  }, y);
  const places = [0, 1500, 3000, 4500, 0, 3000, 1500];
  for (const y of places) { await visit(y); await drawnToFit(page); }
  for (const y of places) {
    await visit(y);
    const all = await misses(page);
    assert.deepEqual(all, all.map(() => 'fits'));
  }
}, { game: 'zenless' });

// Pictures that are late: whoever is used again may show nothing for a moment, and never the one before.
check('a row used again never shows the picture of the one before', async (page) => {
  await list(page).waitFor();
  const look = (y) => list(page).evaluate(async (box, y) => {
    box.scrollTop = y;
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    return [...box.querySelectorAll('.window > [role=listitem]:not([hidden])')].flatMap((row) => {
      const icon = row.querySelector('.icon'), name = row.querySelector('.name')?.textContent;
      if (!icon) return [];
      const img = icon.querySelector('img'), canvas = icon.querySelector('canvas');
      if (img && getComputedStyle(img).visibility === 'visible' && !img.complete) return [{ name, shows: 'the one before' }];
      // The drawn pictures have a colour of their own each.
      const dot = canvas?.getContext('2d').getImageData(canvas.width >> 1, canvas.height >> 1, 1, 1).data;
      return [{ name, shows: dot?.[3] ? dot.join() : null, letter: !!icon.querySelector('.initial') }];
    });
  }, y);
  const places = [0, 2500, 5000, 800, 7500, 100, 5200, 2600];
  const seen = [];
  for (const [i, y] of places.entries()) { seen.push(...await look(y)); await sleep(i % 4 * 40); }
  for (const y of places) {
    await look(y);
    await page.waitForFunction(() => !document.querySelector('.list .window > :not([hidden]) .initial'), null, { timeout: 15000 });
    seen.push(...await look(y));
  }
  // Each has been seen now: it is there with its row.
  const again = [];
  for (const y of places) again.push(...await look(y));
  seen.push(...again);
  assert.deepEqual(seen.filter((one) => one.shows === 'the one before'), []);
  const colours = new Map();
  for (const { name, shows } of seen) if (shows) colours.set(name, (colours.get(name) ?? new Set()).add(shows));
  assert.ok(colours.size > 10);
  assert.deepEqual([...colours].filter(([, all]) => all.size > 1).map(([name]) => name), []);
  assert.deepEqual(again.filter((one) => !one.shows || one.letter), []);
}, { pictures: async () => { await sleep(60); return true; } });

check('the picture a key brings does not fade in', async (page) => {
  await list(page).waitFor();
  await sleep(1500); // what the page opened with
  await find(page).focus();
  await page.evaluate(() => {
    window.fades = 0;
    document.addEventListener('transitionrun', (e) => { if (e.target.matches('.list canvas')) window.fades++; });
  });
  await page.keyboard.press('Z'); // names that were not on screen before
  await page.waitForFunction(() => document.querySelectorAll('.list canvas').length > 0 && !document.querySelector('.list .window > :not([hidden]) .initial'));
  await sleep(100);
  assert.equal(await page.evaluate(() => window.fades), 0);
}, { still: false, query: '?pulls=50000', pictures: async () => { await sleep(100); return true; } });

// The third picture that is asked for is never answered, the others come 150 ms late. How many are on their way at once says
// whether they are fetched one after the other.
let pictureCount = 0, underWay = 0, mostUnderWay = 0;
check('a picture that hangs holds up no other', async (page) => {
  await list(page).waitFor();
  await page.waitForFunction(() => {
    const box = document.querySelector('.list [role=list]'), view = box.getBoundingClientRect();
    const icons = [...box.querySelectorAll('.window > :not([hidden]) .icon')].filter((icon) => {
      const at = icon.getBoundingClientRect();
      return at.bottom > view.top && at.top < view.bottom;
    });
    return icons.length > 6 && icons.filter((icon) => !icon.querySelector('canvas')).length <= 1;
  }, null, { timeout: 8000 });
  assert.ok(mostUnderWay > 6, `${mostUnderWay} at once`);
}, { query: '?pulls=1200', pictures: async () => {
  if (++pictureCount === 3) await new Promise(() => {});
  mostUnderWay = Math.max(mostUnderWay, ++underWay);
  await sleep(150);
  underWay--;
  return true;
} });

check('offline picture shows the game emblem', async (page) => {
  await list(page).waitFor();
  await list(page).locator('.face svg text').first().waitFor();
}, { pictures: false });

/** What has the focus, by its name or its words. */
const focused = (page) => page.evaluate(() => document.activeElement.getAttribute('aria-label') ?? document.activeElement.textContent.trim());
/** Whether the focus is on something that can be seen in `box`. */
const inView = (box) => box.evaluate((node) => {
  const it = document.activeElement.getBoundingClientRect(), view = node.getBoundingClientRect();
  return node !== document.activeElement && node.contains(document.activeElement) && it.bottom > view.top && it.top < view.bottom;
});
/** Presses a page key until the row with the focus is gone for good: the list has the focus then, and the key still moves it. */
const pageOn = async (page, box, key, pages) => {
  for (let i = 0; i < pages; i++) { await page.keyboard.press(key); await sleep(200); }
  const was = await box.evaluate((node) => node.scrollTop);
  await page.keyboard.press(key);
  await sleep(300);
  assert.notEqual(await box.evaluate((node) => node.scrollTop), was);
};

check('the focus stays with the months when its month is gone', async (page) => {
  await list(page).waitFor();
  const months = page.getByRole('list', { name: 'Months' });
  await months.getByRole('button').first().focus();
  await page.keyboard.press('Enter');
  await pageOn(page, months, 'PageDown', 6);
  assert.equal(await focused(page), 'Months');
  const was = await months.evaluate((node) => node.scrollTop);
  await page.keyboard.press('Tab');
  assert.ok(await inView(months)); // and not one of the rows kept above
  assert.ok(Math.abs(await months.evaluate((node) => node.scrollTop) - was) < 120);
}, { width: 2560, height: 1440, query: '?pulls=50000' });

check('the focus stays with the pulls when the row of a question goes', async (page) => {
  await gotoEnd(page);
  await button(page, 'I did').focus();
  await pageOn(page, list(page), 'PageUp', 2);
  assert.equal(await focused(page), 'Pulls');
}, late);

check('a refresh that moves a question leaves the focus in the list', async (page) => {
  await list(page).waitFor();
  for (let step = 0; step < 25 && !await button(page, 'I did').count(); step++) {
    await list(page).evaluate((node) => { node.scrollTop += node.clientHeight; });
    await sleep(40);
  }
  await button(page, 'I did').focus();
  await page.evaluate(() => { window.added = 3; });
  await reload(page);
  assert.equal(await focused(page), 'Pulls');
}, { ...refreshed, game: 'star_rail', prefs: { accountOf: { star_rail: '600135792' } } });

// The question is just above the view, in the rows that are kept there: Tab does not go back up to it.
check('Tab leaves the pulls when nothing to press is in view', async (page) => {
  await list(page).waitFor();
  for (let step = 0; step < 25 && !await button(page, 'I did').count(); step++) {
    await list(page).evaluate((node) => { node.scrollTop += node.clientHeight; });
    await sleep(40);
  }
  await list(page).evaluate((node) => {
    const answers = [...node.querySelectorAll('button')].find((b) => b.textContent.includes('I did'));
    node.scrollTop += answers.closest('[role=listitem]').getBoundingClientRect().bottom - node.getBoundingClientRect().top + 8;
    return new Promise((drawn) => { requestAnimationFrame(() => requestAnimationFrame(drawn)); }); // the list has taken the new place
  });
  await button(page, 'I did').waitFor({ state: 'attached' }); // kept, above the view; after a leap the list draws it only once it rests
  await list(page).focus();
  const was = await list(page).evaluate((node) => node.scrollTop);
  await page.keyboard.press('Tab');
  assert.equal(await list(page).evaluate((node) => node.contains(document.activeElement)), false);
  assert.equal(await list(page).evaluate((node) => node.scrollTop), was);
}, { game: 'star_rail', prefs: { accountOf: { star_rail: '600135792' } }, width: 640, height: 480 });

check('the marked month comes into view, but not under the pointer or the focus', async (page) => {
  await list(page).waitFor();
  const months = page.getByRole('list', { name: 'Months' });
  const scroll = async (share) => {
    await list(page).evaluate((box, share) => { box.scrollTop = box.scrollHeight * share; }, share);
    await sleep(200);
  };
  const marked = () => months.evaluate((box) => {
    const month = box.querySelector('[role=listitem]:not([hidden]) [aria-current=true]'), view = box.getBoundingClientRect();
    return !!month && month.getBoundingClientRect().top >= view.top - 1 && month.getBoundingClientRect().bottom <= view.bottom + 1;
  });
  const place = () => months.evaluate((box) => box.scrollTop);
  await page.mouse.move(900, 700); // over the pulls
  for (const share of [0.5, 0.9, 0.2, 0]) {
    await scroll(share);
    assert.ok(await marked(), `at ${share}`);
  }
  await months.hover();
  let was = await place();
  await scroll(0.6);
  assert.equal(await place(), was);
  await page.mouse.move(900, 700);
  await scroll(0.3);
  assert.ok(await marked());
  await months.getByRole('button').first().focus();
  was = await place();
  await scroll(0.8);
  assert.equal(await place(), was);
}, { width: 2560, height: 1440, query: '?pulls=50000' });

for (const game of ['genshin', 'star_rail', 'zenless']) check(`50,000 fits beside all pools: ${game}`, async (page) => {
  await list(page).waitFor();
  const number = page.locator('.pools label').first().locator('.all');
  assert.equal(await number.textContent(), '50,000');
  const [words, column] = await number.evaluate((all) => {
    const text = document.createRange();
    text.selectNodeContents(all);
    return [text.getBoundingClientRect().width, 3 * parseFloat(getComputedStyle(document.documentElement).fontSize)];
  });
  assert.ok(words <= column, `${words} wide in ${column}`);
}, { game, width: 1440, query: '?pulls=50000' });

const app = await startApp();
const requested = process.argv.slice(2);
const queue = cases.filter(({ name }) => !requested.length || requested.some((word) => name.includes(word)));
async function runNext() {
  for (let item; (item = queue.shift());) {
    const { name, run, options: { query = '', game = 'genshin', ...options } } = item;
    const { page, errors, browser } = await openBrowser({
      still: true, store: { 'wishtory.page': 'history', 'wishtory.game': game }, ...options
    });
    try {
      page.setDefaultTimeout(3500);
      await page.goto(app.url + '/' + query, { timeout: 30000 });
      await page.locator('#page[aria-busy=false]').waitFor({ timeout: 15000 });
      await run(page);
      assert.deepEqual([...errors, ...await misfits(page)], []);
      console.log('PASS', name);
    } catch (error) {
      console.error('FAIL', name, error.message.slice(0, 600), errors);
      process.exitCode = 1;
    } finally { await browser.close(); }
  }
}
try { await Promise.all(Array.from({ length: Number(process.env.E2E_SLOTS || 3) }, runNext)); }
finally { app.stop(); }
