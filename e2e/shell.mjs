// Checks what every page stands on, in a real browser on the mock: moving between games, accounts and pages, the
// keyboard, and focus. Run `npm run e2e:shell`; E2E_URL uses a server that is already running.
import assert from 'node:assert/strict';
import { openBrowser, startApp } from './harness.mjs';

const app = await startApp();
let failed = 0;

/** Runs one check in a window of its own. */
async function check(name, { query = '', prefs = {}, store = {}, mock, ...options }, run) {
  const { browser, page, errors } = await openBrowser(options);
  await page.addInitScript(([p, s]) => {
    if (sessionStorage.getItem('seeded')) return;
    sessionStorage.setItem('seeded', '1');
    localStorage.setItem('wishtory.prefs.v1', JSON.stringify(p));
    for (const [key, value] of Object.entries(s)) localStorage.setItem(key, value);
  }, [prefs, store]);
  if (mock) await page.addInitScript(mock);
  try {
    await page.goto(`${app.url}/${query}`);
    await page.locator('#page h2').first().waitFor();
    await run(page);
    assert.deepEqual(errors, []);
    console.log(`ok   ${name}`);
  } catch (e) {
    failed++;
    console.log(`FAIL ${name}\n     ${String(e.message).split('\n').slice(0, 12).join('\n     ')}`);
    await page.screenshot({ path: `e2e/out/failed-${failed}.png` }).catch(() => {});
  } finally { await browser.close(); }
}

const tab = (page, name) => page.getByRole('tablist').first().getByRole('tab', { name });
const heading = (page) => page.locator('main h1').first();
const focused = (page) => page.evaluate(() => { const e = document.activeElement; return e.id || e.getAttribute('aria-label') || e.textContent.trim(); });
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

await check('every page can be reached and shows itself', {}, async (page) => {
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
  await check(`ten quick switches never show another account, ${name}`, { query: '?gallery&slow=1', mock: stamped, ...options }, async (page) => {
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

await check('two clicks in one moment end where the last one pointed', {}, async (page) => {
  await page.evaluate(() => {
    const click = (name) => document.querySelector(`button[aria-label="${name}"]`).click();
    click('Honkai: Star Rail'); click('Zenless Zone Zero'); click('Genshin Impact'); click('Zenless Zone Zero');
  });
  await becomes(() => heading(page).textContent(), 'Zenless Zone Zero');
  await page.waitForTimeout(500);
  assert.equal(await heading(page).textContent(), 'Zenless Zone Zero');
  assert.equal(await page.evaluate(() => document.documentElement.dataset.move), undefined);
});

await check('tabs work with the keyboard', {}, async (page) => {
  await tab(page, 'Overview').focus();
  await page.keyboard.press('ArrowRight');
  await becomes(() => tab(page, 'History').getAttribute('aria-selected'), 'true');
  assert.equal(await focused(page), 'tab-history');
  await page.keyboard.press('End');
  await becomes(() => focused(page), 'tab-collection');
  await page.keyboard.press('ArrowRight');
  await becomes(() => focused(page), 'tab-overview');
  await becomes(() => tab(page, 'Overview').getAttribute('aria-selected'), 'true');
  assert.equal(await page.getByRole('tab', { selected: true }).count(), 1);
  assert.equal(await page.locator('[role=tab][tabindex="0"]').count(), 1);
  assert.equal(await page.locator('#page').getAttribute('aria-labelledby'), 'tab-overview');
});

await check('the account menu works with the keyboard and gives focus back', {}, async (page) => {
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

await check('two accounts with the same nickname', {
  mock: () => { window.__wishtoryMock = { list_accounts: async (_, real) => (await real()).map((a) => ({ ...a, nickname: 'Same' })) }; }
}, async (page) => {
  await page.getByRole('button', { name: /^Account:/ }).click();
  assert.equal(await page.getByRole('menuitemradio', { name: /^Same/ }).count(), 2);
});

await check('a dialog keeps focus inside, closes in every way, and gives focus back', { query: '?gallery' }, async (page) => {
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
  await dialog.getByRole('button', { name: 'Close this window' }).click();
  await closed();
  await open();
  await page.mouse.click(20, 400);
  await closed();
  await open();
  await dialog.getByRole('button', { name: 'Delete 1,200 pulls' }).click();
  await closed();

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
    document.querySelector('dialog button[aria-label="Close this window"]').click();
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

await check('every icon button says its name and shortcut in a tooltip', {}, async (page) => {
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

await check('the smallest window zoomed to 200% shows everything', { width: 490, height: 320 }, async (page) => {
  await page.evaluate(async () => {
    const { backend } = await import('/src/lib/backend/client.ts');
    const { library, session } = await import('/src/lib/state/index.ts');
    await backend.setAccountNickname('genshin', session.account.uid, 'Wise and Belle of the Random Play shop');
    await library.reload();
  });
  await page.getByText('Wise and Belle of the Random Play shop').waitFor();
  for (const key of ['Control+1', 'Control+2', 'Control+3', 'Control+,']) {
    await page.keyboard.press(key);
    await page.waitForTimeout(400);
    assert.deepEqual(await page.evaluate(() => [...document.querySelectorAll('nav button, header *, #page')].filter((e) => {
      const box = e.getBoundingClientRect();
      return !e.closest('.visually-hidden') && box.width && (box.right > innerWidth || box.bottom > innerHeight || e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflow === 'hidden');
    }).map((e) => e.outerHTML.slice(0, 80))), []);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 490);
  }
});

await check('the shortcuts', {}, async (page) => {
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

await check('a refresh can be stopped, and names its own game', { query: '?slow=1' }, async (page) => {
  await page.getByRole('button', { name: 'Refresh', exact: true }).click();
  await page.keyboard.press('Control+2');
  await page.getByText(/^Genshin: Reading/).waitFor();
  await page.getByRole('button', { name: 'Stop refresh' }).click();
  await page.getByText(/^Genshin: Refresh stopped/).waitFor({ timeout: 5000 });
  assert.equal(await page.getByRole('button', { name: 'Refresh', exact: true }).count(), 1);
});

await check('a failed refresh says what to do next', {
  mock: () => { window.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'failed', error: { code: 'auth_expired', message: 'The history link has expired.' } }) }; }
}, async (page) => {
  await page.keyboard.press('Control+r');
  await page.getByRole('alert').getByText('In Genshin, open Wish, then History, let the list load, then refresh again.').waitFor();
});

await check('the link a person pastes does not stay in the window', { query: '?slow=1' }, async (page) => {
  const open = async () => {
    await page.getByRole('button', { name: /^Account:/ }).click();
    await page.getByRole('menuitem', { name: 'Use a history link' }).click();
  };
  await open();
  const field = page.getByRole('textbox', { name: 'History link' });
  await field.fill('example.com');
  assert.equal(await page.getByRole('alert').count(), 0);
  await page.keyboard.press('Tab');
  await page.getByRole('alert').getByText('Paste the whole address').waitFor();
  await page.getByRole('button', { name: 'Read pulls from link' }).click();
  await becomes(() => field.evaluate((e) => document.activeElement === e), true);
  await field.fill('https://example.com/log?authkey=SECRET');
  assert.equal(await page.getByRole('alert').count(), 0);
  await page.getByRole('button', { name: 'Read pulls from link' }).click();
  await page.getByText(/Reading/).waitFor();
  assert.ok(!(await page.content()).includes('SECRET'));
  assert.ok(!(await page.evaluate(() => JSON.stringify(localStorage))).includes('SECRET'));
  await page.getByText('10 new pulls saved.').waitFor({ timeout: 8000 });
  await open();
  assert.equal(await page.getByRole('textbox', { name: 'History link' }).inputValue(), '');
});

await check('scroll comes back where it was left', { query: '?gallery', height: 700 }, async (page) => {
  await page.locator('#page').evaluate((e) => { e.scrollTop = 400; });
  await page.waitForTimeout(50);
  await page.keyboard.press('Control+2');
  await becomes(() => page.locator('#page').evaluate((e) => e.scrollTop), 0);
  await page.keyboard.press('Control+1');
  await becomes(() => page.locator('#page').evaluate((e) => e.scrollTop), 400);
});

await check('a list of 50,000 rows draws only what is seen', { query: '?gallery' }, async (page) => {
  const list = page.getByRole('list', { name: 'Example rows' });
  assert.ok((await list.getByRole('listitem').count()) < 40);
  await page.getByRole('button', { name: 'Go to row 40,000' }).click();
  await list.getByText('Row 40,001', { exact: true }).waitFor();
  await list.evaluate((e) => { e.scrollTop = e.scrollHeight; });
  await list.getByText('Row 49,999', { exact: true }).waitFor();
  assert.ok((await list.getByRole('listitem').count()) < 40);
});

await check('pictures stay after the catalog is loaded again', { query: '?gallery' }, async (page) => {
  // The harness blocks the picture servers, so this one answers itself.
  await page.unroute(/enka\.network|githubusercontent/);
  await page.route(/enka\.network|githubusercontent/, (r) => r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>' }));
  await page.reload();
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

await check('the first start and a start that fails', { query: '?accounts=0' }, async (page) => {
  await page.getByText('No account yet').waitFor();
  await page.addInitScript(() => { window.__wishtoryMock = { startup_error: () => ({ code: 'database', message: 'The data folder cannot be opened.' }) }; });
  await page.reload();
  await page.getByRole('heading', { name: 'Wishtory could not start' }).waitFor();
  await page.getByText('The data folder cannot be opened.').waitFor();
});

await check('a history that cannot be read says so, and can be tried again', {
  query: '?gallery', mock: () => { window.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The history file is damaged.' }; } }; }
}, async (page) => {
  await page.getByRole('alert').getByText('The history file is damaged.').waitFor();
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.getByRole('button', { name: 'Copy error details' }).first().click();
  await page.getByText('Error details copied.').waitFor();
  assert.match(await page.evaluate(() => navigator.clipboard.readText()), /^Wishtory .*\nPage: overview, genshin\nError: database\nThe history file is damaged\.$/);
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await page.getByRole('button', { name: 'Try again' }).click();
  await page.locator('[data-pity]').waitFor();
  assert.equal(await page.getByText('The history file is damaged.').count(), 0);
});

await check('the look follows the choice and the system', { scheme: 'light' }, async (page) => {
  const look = () => page.evaluate(() => ({ ...document.documentElement.dataset }));
  await becomes(look, { game: 'genshin', mode: 'light', motion: 'on' });
  await page.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' });
  await becomes(look, { game: 'genshin', mode: 'dark', motion: 'off' });
  await page.keyboard.press('Control+2');
  await becomes(look, { game: 'star_rail', mode: 'dark', motion: 'off' });
});

await check('theme, brightness and animations change at once and are kept', { store: { 'wishtory.page': 'settings' } }, async (page) => {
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

await check('numbers count to the right end', { query: '?gallery' }, async (page) => {
  const number = page.locator('.number');
  await becomes(() => number.textContent(), '61');
  await page.getByRole('button', { name: 'Count to another number' }).click();
  await becomes(() => number.textContent(), '1,234');
});

app.stop();
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(failed ? 1 : 0);
