// Opens the real Svelte window on the mock backend and checks the things that have broken before. Unlike
// `svelte-check` and the build, this renders the page, so it catches layout and runtime failures.
// Usage: npm run e2e  (needs `npx playwright install chromium` once; see e2e/harness.mjs for env options)
import { openBrowser, sleep, startApp } from './harness.mjs';

const GAMES = [['genshin', 'Genshin'], ['star_rail', 'Star Rail'], ['zenless', 'Zenless Zone Zero']];
const INFO_TITLE = { genshin: 'Genshin Impact', star_rail: 'Honkai: Star Rail', zenless: 'Zenless Zone Zero' };
const results = [];
async function check(name, fn) {
  try { const detail = await fn(); results.push([true, name, detail]); }
  catch (e) { results.push([false, name, e.message]); }
}
const must = (cond, msg) => { if (!cond) throw new Error(msg); };
const calls = (page) => page.evaluate(() => { const c = window.__wishtoryCalls ?? []; window.__wishtoryCalls = []; return c; });
const goGame = async (page, label) => { await page.getByRole('button', { name: new RegExp(label) }).first().click(); await sleep(1400); };

const app = await startApp();
try {
  // 1. Nothing is cut off, at the smallest and the default window size, on every game and on Settings.
  for (const [w, h] of [[980, 640], [1240, 770]]) {
    const { browser, page, errors } = await openBrowser({ width: w, height: h });
    await page.goto(app.url); await page.waitForSelector('.shell'); await sleep(1200);
    for (const [, label] of GAMES) {
      await check(`${w}x${h} ${label}: content scrolls inside the window`, async () => {
        await goGame(page, label);
        const m = await page.evaluate(() => { const c = document.querySelector('.content'); return { main: document.querySelector('.main').getBoundingClientRect().height, win: innerHeight, bar: document.querySelector('.statusbar').getBoundingClientRect().bottom, can: c.scrollHeight > c.clientHeight }; });
        must(m.main <= m.win + 1, `.main is ${Math.round(m.main)}px in a ${m.win}px window`);
        must(m.bar <= m.win + 1, `the status bar is off screen (bottom ${Math.round(m.bar)}px)`);
        return m.can ? 'scrolls' : 'fits';
      });
    }
    await check(`${w}x${h} Settings: reachable`, async () => {
      await page.getByRole('button', { name: /Settings/ }).click(); await sleep(600);
      await page.mouse.move(600, 300); await page.mouse.wheel(0, 4000); await sleep(300);
      const r = await page.getByText('Diagnostics').first().boundingBox();
      const win = await page.evaluate(() => innerHeight);
      must(r && r.y >= 0 && r.y + r.height <= win, `the last Settings section is at y=${r ? Math.round(r.y) : 'missing'} in a ${win}px window`);
    });
    await check(`${w}x${h}: no page errors`, async () => { must(errors.length === 0, errors[0]); });
    await browser.close();
  }

  // 2. A 10-pull can return the same 4★ twice in the same second; that must not blank the Overview.
  {
    const { browser, page, errors } = await openBrowser({ init: () => {
      window.__wishtoryMock = { get_pity: async (_a, real) => { const out = await real(); for (const b of out) { const f = b.recent_fours; if (f?.length) f.push({ ...f.at(-1), pity: 3 }); } return out; } };
    } });
    await page.goto(app.url); await page.waitForSelector('.shell'); await sleep(2000);
    await check('same-second duplicate 4★ still renders the Overview', async () => {
      must((await page.locator('.content').innerText()).length > 100, 'the Overview is blank');
      must(errors.length === 0, errors[0]);
    });
    await browser.close();
  }

  // 3. The main flows on the default data.
  {
    const { browser, page, errors } = await openBrowser({ width: 1240, height: 770 });
    await page.goto(app.url); await page.waitForSelector('.shell'); await sleep(2000);

    await check('the catalog is checked once, quietly, at start', async () => {
      const c = (await calls(page)).filter((x) => x.cmd === 'check_catalog');
      must(c.length === 1, `${c.length} catalog checks at start`);
      must(c[0].args.force !== true, 'the automatic check was forced');
    });

    await check('every checkbox has an accessible name', async () => {
      const bad = [];
      for (const name of ['Settings', 'Import', 'Accounts']) {
        await page.getByRole('button', { name: new RegExp(name) }).click(); await sleep(500);
        bad.push(...await page.$$eval('input[type=checkbox]', (els) => els.filter((e) => !e.labels?.length && !e.getAttribute('aria-label') && !e.getAttribute('aria-labelledby')).map((e) => e.outerHTML.slice(0, 80))));
      }
      must(bad.length === 0, `unlabeled: ${bad[0]}`);
    });

    await check('History asks the backend only for the ranks it shows', async () => {
      await goGame(page, 'Genshin'); await calls(page);
      await page.getByRole('tab', { name: 'History' }).click(); await sleep(800);
      const first = (await calls(page)).find((c) => c.cmd === 'get_history');
      must(first?.args.minRank === 4, `minRank was ${first?.args.minRank}`);
      const few = await page.locator('tbody tr').count();
      await page.getByRole('button', { name: 'All pulls' }).click(); await sleep(700);
      const all = await page.locator('tbody tr').count();
      must(all > few, `All pulls listed ${all} rows, 4★+ listed ${few}`);
      return `${few} → ${all} rows`;
    });

    await check('shortcuts: Alt+2 opens Star Rail, Ctrl+, opens Settings', async () => {
      await page.keyboard.press('Alt+2'); await sleep(700);
      must((await page.locator('h1').first().innerText()).toUpperCase().includes('STAR RAIL'), 'Alt+2 did nothing');
      await page.keyboard.press('Control+,'); await sleep(500);
      must((await page.locator('h1').first().innerText()).toUpperCase().includes('SETTINGS'), 'Ctrl+, did nothing');
    });

    await check('Settings shows when the catalog was checked in sensible units', async () => {
      await page.getByRole('button', { name: /Settings/ }).click(); await sleep(500);
      const text = await page.getByText(/Names, banners and pity rules update/).first().innerText();
      must(/checked 1 h ago/.test(text), `expected "checked 1 h ago", got: ${text.slice(0, 70)}`);
    });

    await check('the status bar and Settings show the catalog\'s date, not a release counter', async () => {
      // The counters (the manifest\'s and each feed\'s) only exist so apps can tell which release is newer; people
      // see the day the release was published. The mock keeps them different from each other and from the date.
      const real = await page.evaluate(async () => {
        const mock = await import('/src/lib/mock.ts');
        const status = await mock.invoke('get_catalog_status');
        return { feed: (await mock.invoke('get_catalog')).catalog_version, one: status.version, day: status.generated_at.slice(0, 10).replaceAll('-', '.') };
      });
      must(real.feed !== real.one, `the mock gives both counters the same number (${real.one}), so this check proves nothing`);
      const settingsText = await page.getByText(/Names, banners and pity rules update/).first().innerText();
      const settings = settingsText.match(/Version (\d{4}\.\d{2}\.\d{2})/)?.[1];
      const barText = await page.locator('.statusbar').innerText();
      const bar = barText.match(/Catalog (\d{4}\.\d{2}\.\d{2})/)?.[1];
      must(settings && bar, `could not read both dates (Settings: ${settingsText.slice(0, 40)}, status bar: ${barText.slice(-30)})`);
      must(settings === bar, `Settings says Version ${settings}, the status bar says Catalog ${bar}`);
      must(bar === real.day, `the status bar shows ${bar}, the catalog was published ${real.day}`);
    });

    for (const [id, label] of GAMES.slice(1)) {
      await goGame(page, label);
      await check(`${label}: no keyframes drive layout or paint`, async () => {
        // Reads every @keyframes in the stylesheet, so an animation that is not running right now is checked too.
        const { bad, inspected } = await page.evaluate(() => {
          const deny = /^(left|right|top|bottom|width|height|margin.*|padding.*|backgroundPosition|boxShadow|borderWidth|filter)$/;
          const found = new Set();
          let inspected = 0;
          for (const sheet of document.styleSheets) for (const r of sheet.cssRules) {
            if (!(r instanceof CSSKeyframesRule)) continue;
            inspected++;
            for (const k of r.cssRules) for (const p of k.style) { const camel = p.replace(/-([a-z])/g, (_, c) => c.toUpperCase()); if (deny.test(camel)) found.add(`${r.name}:${p}`); }
          }
          return { bad: [...found], inspected };
        });
        must(inspected >= 8, `only ${inspected} keyframes were found, so nothing was checked`);
        must(bad.length === 0, bad.join(', '));
      });
      await check(`${label}: keyboard focus is visible`, async () => {
        await page.evaluate(() => document.documentElement.setAttribute('data-motion', 'off'));
        const btn = page.locator('.btn.primary').first();
        const box = await btn.boundingBox();
        const clip = { x: box.x - 8, y: box.y - 8, width: box.width + 16, height: box.height + 16 };
        await page.mouse.move(2, 2); await page.keyboard.press('Shift'); await btn.evaluate((e) => e.blur()); await sleep(250);
        const before = await page.screenshot({ clip });
        await page.keyboard.press('Tab'); await btn.focus(); await sleep(250);
        const after = await page.screenshot({ clip });
        must(!before.equals(after), 'focusing the button changes nothing on screen');
        await page.evaluate(() => document.documentElement.setAttribute('data-motion', 'on'));
      });
    }
    for (const [, label] of GAMES) {
      await check(`${label}: the view is a tab panel named by its tab, and each tab points at it`, async () => {
        await goGame(page, label);
        for (const view of ['Overview', 'History']) {
          await page.getByRole('tab', { name: view }).click(); await sleep(600);
          const m = await page.evaluate((name) => {
            const tab = [...document.querySelectorAll('[role=tab]')].find((t) => t.textContent.trim() === name);
            const panel = document.getElementById(tab.getAttribute('aria-controls') ?? '');
            return { panels: document.querySelectorAll('[role=tabpanel]').length, found: !!panel, role: panel?.getAttribute('role'), label: panel?.getAttribute('aria-labelledby'), tabId: tab.id, selected: tab.getAttribute('aria-selected') };
          }, view);
          must(m.found && m.role === 'tabpanel', `${view}: aria-controls does not lead to a tabpanel`);
          must(m.panels === 1, `${view}: ${m.panels} tab panels on the page`);
          must(m.label === m.tabId && m.selected === 'true', `${view}: the panel is named by ${m.label}, not by its own tab ${m.tabId}`);
          await page.getByRole('tabpanel', { name: view }).waitFor({ timeout: 2000 });
        }
      });
    }
    for (const [, label] of GAMES) {
      await check(`${label}: a pool card never repeats its title as its label`, async () => {
        await goGame(page, label);
        await page.getByRole('tab', { name: 'Overview' }).click(); await sleep(800);
        const cards = await page.$$eval('.pool', (els) => els.map((e) => [e.querySelector('.kind')?.textContent.trim(), e.querySelector('.ttl')?.textContent.trim()]));
        must(cards.length >= 3, `only ${cards.length} pool cards, so nothing was checked`);
        const repeated = cards.filter(([kind, title]) => kind !== undefined && kind === title).map(([, t]) => t);
        must(repeated.length === 0, `title repeated as label: ${repeated.join(', ')}`);
      });
      await check(`${label}: the old route, station and channel widgets are gone, and no card sticks out of the column`, async () => {
        const gone = await page.locator('.route, .train, .station, .channel, .livecard, .ring').count();
        must(gone === 0, `${gone} elements of the removed widgets are still on the page`);
        const n = await page.locator('.pool').count();
        for (let i = 0; i < n; i++) {
          await page.locator('.pool').nth(i).hover(); await sleep(350);
          const m = await page.evaluate((k) => {
            const r = document.querySelectorAll('.pool')[k].getBoundingClientRect(); const p = document.querySelector('.page').getBoundingClientRect();
            return { left: p.left - r.left, right: r.right - p.right };
          }, i);
          must(m.left <= 0.5 && m.right <= 0.5, `card ${i + 1} hovered sticks out ${Math.max(m.left, m.right).toFixed(1)}px past the page column`);
        }
        await page.mouse.move(2, 2);
      });
    }
    // The page must never show one game's words while another game is being opened. Sample every frame for 500 ms.
    {
      // Case does not matter: Star Rail and Zenless set their titles in capitals with CSS, and innerText reports that.
      const words = { genshin: /Primogem|Wishing|Wish\b/i, star_rail: /Warp|Stellar Jade|Boarding/i, zenless: /Channel|Polychrome|On air|S-rank/i };
      const names = Object.fromEntries(GAMES.map(([id, label]) => [id, label]));
      for (const [from] of GAMES) for (const [to] of GAMES) {
        if (from === to) continue;
        await check(`switching ${from} → ${to} never shows ${from}'s words`, async () => {
          await goGame(page, names[from]); await page.getByRole('tab', { name: 'Overview' }).click(); await sleep(700);
          await page.evaluate(() => { window.__seen = []; const tick = () => { window.__seen.push(document.querySelector('.main').innerText); window.__raf = requestAnimationFrame(tick); }; tick(); });
          await page.getByRole('button', { name: new RegExp(names[to]) }).first().click(); await sleep(500);
          const frames = await page.evaluate(() => { cancelAnimationFrame(window.__raf); return window.__seen; });
          // a frame may belong wholly to the game being left (before the click lands) or wholly to the new one; never a mix
          const has = (fr, s) => fr.toLowerCase().includes(s.toLowerCase());
          must(frames.length >= 10 && has(frames.at(-1), INFO_TITLE[to]), `only ${frames.length} frames were sampled, or the last one is not ${to}'s page`);
          const mixed = frames.filter((fr) => has(fr, INFO_TITLE[to]) && words[from].test(fr));
          must(mixed.length === 0, `${mixed.length} of ${frames.length} frames show ${to}'s title together with ${from}'s words`);
          must(!words[from].test(frames.at(-1)), `${from}'s words are still shown after the switch`);
        });
      }
    }
    await check('Zenless: every featured 5-star of every banner has a picture and banner artwork address', async () => {
      // Real data, not the mock: the bundled picture table is a snapshot of Enka's store, so an agent or W-Engine that
      // came after it must be covered by the naming rule in icons.ts, or its banner shows a bare letter.
      const m = await page.evaluate(async () => {
        const icons = await import('/src/lib/icons.ts');
        const catalog = (await import('/catalog/catalog.json')).default;
        const banners = (await import('/catalog/banners.json')).default.banners.filter((b) => b.game === 'nap');
        const byId = new Map(catalog.items.filter((i) => i.game === 'nap').map((i) => [i.id, i]));
        const without = [];
        let checked = 0;
        for (const b of banners) for (const id of b.featured_5) {
          const item = byId.get(id); checked++;
          if (!item) { without.push(`${b.id}: item ${id} is not in the catalog`); continue; }
          if (!icons.iconUrls(item).length || !icons.artUrls(item).length) without.push(`${item.name} (${id}, ${b.id})`);
        }
        const guess = (item) => icons.artUrls({ game: 'nap', name: 'x', ...item }).map((u) => u.replace('https://enka.network', ''));
        return {
          checked, without, banners: banners.length,
          agent: guess({ id: '1701', kind: 'character', rarity: 5 }), engine: guess({ id: '14170', kind: 'weapon', rarity: 5 }),
          unknownEngine: guess({ id: '13999', kind: 'weapon', rarity: 4 }), oldAgent: guess({ id: '1099', kind: 'character', rarity: 4 }),
        };
      });
      must(m.banners >= 20 && m.checked >= 40, `only ${m.banners} banners and ${m.checked} featured items were checked`);
      must(m.without.length === 0, `no picture address for: ${m.without.join('; ')}`);
      must(m.agent.join() === '/ui/zzz/IconRole1701.png,/ui/zzz/IconRoleCircle1701.png', `new agent: ${m.agent.join()}`);
      must(m.engine.join() === '/ui/zzz/Weapon_S_1701.png', `new S-rank W-Engine: ${m.engine.join()}`);
      must(m.unknownEngine.length === 0 && m.oldAgent.length === 0, 'names that cannot be derived must give no address, not a guess');
    });

    for (const [, label] of GAMES) {
      await check(`${label}: the Import page's radio buttons use the game accent`, async () => {
        await goGame(page, label);
        await page.getByRole('button', { name: /Import/ }).first().click(); await sleep(800);
        const m = await page.evaluate(() => {
          const probe = document.createElement('i'); probe.style.color = getComputedStyle(document.documentElement).getPropertyValue('--accent'); document.body.append(probe);
          const accent = getComputedStyle(probe).color; probe.remove();
          return { accent, radio: getComputedStyle(document.querySelector('input[type=radio]')).accentColor, box: getComputedStyle(document.querySelector('input[type=checkbox]') ?? document.querySelector('input[type=radio]')).accentColor };
        });
        must(m.radio === m.accent, `radio accent-color is ${m.radio}, the game accent is ${m.accent}`);
      });
    }
    for (const [, label] of GAMES) {
      await check(`${label}: History timeline stays inside its panel`, async () => {
        await goGame(page, label);
        await page.getByRole('tab', { name: 'History' }).click(); await sleep(900);
        const m = await page.evaluate(() => {
          const box = document.querySelector('.timeline')?.getBoundingClientRect();
          if (!box) return null;
          const dots = [...document.querySelectorAll('.timeline .dot')].map((d) => d.getBoundingClientRect());
          const track = document.querySelector('.timeline .track').getBoundingClientRect();
          const ends = document.querySelector('.timeline .ends').getBoundingClientRect();
          return { dots: dots.length, outside: dots.filter((d) => d.left < box.left || d.right > box.right || d.top < box.top || d.bottom > box.bottom).length, labelsBelowTrack: ends.top > track.bottom, labelsInside: ends.right <= box.right + 1 && ends.bottom <= box.bottom };
        });
        must(m, 'no timeline is shown');
        must(m.outside === 0, `${m.outside} of ${m.dots} dots lie outside the panel`);
        must(m.labelsBelowTrack && m.labelsInside, 'the date labels are not under the track inside the panel');
        await page.getByRole('tab', { name: 'Overview' }).click(); await sleep(300);
      });
    }

    await check('History: the time column is never clipped at 1024 px', async () => {
      await page.setViewportSize({ width: 1024, height: 700 });
      await goGame(page, 'Genshin'); await page.getByRole('tab', { name: 'History' }).click(); await sleep(600);
      await page.getByRole('button', { name: 'All pulls' }).click(); await sleep(700);
      const clipped = await page.$$eval('tbody tr:not(.day) td:last-child', (els) => els.filter((e) => e.scrollWidth > e.clientWidth + 1).length);
      const over = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth + 1);
      await page.setViewportSize({ width: 1240, height: 770 });
      must(clipped === 0, `${clipped} time cells are clipped`);
      must(!over, 'the page scrolls sideways');
    });

    await check('Ctrl+R pressed three times starts one refresh', async () => {
      await goGame(page, 'Genshin'); await calls(page);
      for (let i = 0; i < 3; i++) await page.keyboard.press('Control+r');
      await sleep(800);
      const n = (await calls(page)).filter((c) => c.cmd === 'refresh_from_game').length;
      must(n === 1, `${n} refreshes started`);
      await sleep(3500);
    });
    await check('main flows raised no page errors', async () => { must(errors.length === 0, errors[0]); });
    await browser.close();
  }

  // 4. Clicking Refresh again while one is running must not start another.
  {
    const { browser, page } = await openBrowser({ init: () => { window.__wishtoryMock = { list_accounts: async () => [] }; } });
    await page.goto(app.url); await page.waitForSelector('.shell'); await sleep(2000); await calls(page);
    await check('three quick clicks on Refresh start one refresh', async () => {
      const btn = page.locator('.content').getByRole('button', { name: /Refresh/ }).first();
      await btn.click(); await btn.click({ force: true }).catch(() => {}); await btn.click({ force: true }).catch(() => {});
      await sleep(3500);
      const n = (await calls(page)).filter((c) => c.cmd === 'refresh_from_game').length;
      must(n === 1, `${n} refreshes started`);
    });
    await browser.close();
  }
  // 5. Features whose backend existed long before they had a screen.
  {
    const { browser, page, errors } = await openBrowser({ width: 1240, height: 900, init: () => {
      const now = Date.now();
      localStorage.setItem('wishtory.prefs.v1', JSON.stringify({
        lastRefresh: { 'genshin|812345678': now, 'zenless|1300975312': now },
        aliases: { 'genshin|000000000': 'Not saved yet' }
      }));
    } });
    await page.goto(app.url); await page.waitForSelector('.shell'); await sleep(1800);
    await page.getByRole('button', { name: /Settings/ }).click(); await sleep(600);

    await check('Cloud backup: passphrase is checked, then connect, back up, restore, disconnect', async () => {
      const pass = page.getByLabel('Backup passphrase', { exact: true });
      const again = page.getByLabel('Backup passphrase again');
      const signIn = page.getByRole('button', { name: 'Sign in with Google' });
      await pass.fill('short'); await sleep(150);
      must(await signIn.isDisabled(), 'sign-in is enabled with a 5-character passphrase');
      must(await page.getByText('Use at least 10 characters.').count() === 1, 'no hint about the length');
      await pass.fill('a long enough passphrase'); await again.fill('a different one'); await sleep(150);
      must(await signIn.isDisabled(), 'sign-in is enabled although the two passphrases differ');
      await again.fill('a long enough passphrase'); await sleep(150);
      must(await signIn.isEnabled(), 'sign-in stays disabled with a good passphrase');
      await signIn.click();
      await page.getByText(/Connected as/).waitFor({ timeout: 4000 });
      await page.getByRole('button', { name: 'Back up now' }).click();
      await page.getByText(/Last backup/).waitFor({ timeout: 4000 });
      await page.getByRole('button', { name: 'Show backups' }).click(); await sleep(300);
      must(await page.getByRole('button', { name: 'Restore…' }).count() === 1, 'the new backup is not listed');
      await page.getByRole('button', { name: 'Restore…' }).click();
      await page.getByRole('button', { name: 'Restore', exact: true }).click();
      await page.getByText(/Restored/).first().waitFor({ timeout: 4000 });
      await page.getByRole('button', { name: 'Disconnect…' }).click();
      await page.getByRole('button', { name: 'Disconnect', exact: true }).click();
      await page.getByRole('button', { name: 'Sign in with Google' }).waitFor({ timeout: 4000 });
    });

    await check('Game locations: add and remove a prefix folder', async () => {
      const field = page.getByLabel('Prefix folder to add');
      await field.fill('/tmp/e2e-prefix'); await page.getByRole('button', { name: 'Add', exact: true }).click(); await sleep(300);
      must(await page.getByText('/tmp/e2e-prefix').count() === 1, 'the folder was not added');
      await page.locator('.item', { hasText: '/tmp/e2e-prefix' }).getByRole('button', { name: 'Remove' }).click(); await sleep(300);
      must(await page.getByText('/tmp/e2e-prefix').count() === 0, 'the folder was not removed');
    });

    await check('Diagnostics: log can be reloaded, copied and cleared', async () => {
      await page.getByLabel('Keep a log').check(); await sleep(400);
      for (const n of ['Reload', 'Copy', 'Clear']) must(await page.getByRole('button', { name: n, exact: true }).count() >= 1, `no ${n} button`);
    });

    const prefs = () => page.evaluate(() => JSON.parse(localStorage.getItem('wishtory.prefs.v1')));
    await check('Accounts: removing one account forgets only its window-side data', async () => {
      await page.getByRole('button', { name: /Accounts/ }).click(); await sleep(500);
      const section = page.locator('section', { hasText: 'Zenless Zone Zero' });
      await section.getByRole('button', { name: 'Remove' }).click();
      await section.getByRole('button', { name: 'Delete', exact: true }).click(); await sleep(700);
      const p = await prefs();
      must(!('zenless|1300975312' in p.lastRefresh), 'its last-refresh time is still stored');
      must('genshin|812345678' in p.lastRefresh, 'another account lost its last-refresh time');
    });
    await check('Accounts: delete all saved history', async () => {
      await page.getByRole('button', { name: /Accounts/ }).click(); await sleep(500);
      await page.getByRole('button', { name: 'Delete all saved history…' }).click();
      await page.getByRole('button', { name: 'Delete everything' }).click(); await sleep(800);
      must(await page.getByText('No account yet.').count() === 3, 'the accounts are still listed');
      must(await page.getByRole('button', { name: 'Delete all saved history…' }).count() === 0, 'the data panel is still shown with nothing to delete');
      const p = await prefs();
      must(Object.keys(p.lastRefresh).length === 0 && Object.keys(p.aliases).length === 0, `the window still keeps ${JSON.stringify({ lastRefresh: p.lastRefresh, aliases: p.aliases })}`);
    });
    await check('new screens raised no page errors', async () => { must(errors.length === 0, errors[0]); });
    await browser.close();
  }
  // 6. Nicknames live in the database, with the core's rules enforced and the old browser-side copies moved over.
  {
    const { browser, page, errors } = await openBrowser({ width: 1240, height: 900 });
    await page.goto(app.url); await page.waitForSelector('.shell'); await sleep(1800);
    await page.getByRole('button', { name: /Accounts/ }).click(); await sleep(500);
    const field = page.getByLabel('Nickname for UID 812345678');
    const saves = async () => (await calls(page)).filter((c) => c.cmd === 'set_account_nickname');
    await calls(page);

    await check('nickname: saved trimmed, and shown in the header', async () => {
      await field.fill('  Aether  '); await field.press('Enter'); await sleep(500);
      const sent = await saves();
      must(sent.length === 1 && sent[0].args.nickname === '  Aether  ', 'the typed text was not sent to the backend as typed');
      must(await field.inputValue() === 'Aether', `the field shows ${JSON.stringify(await field.inputValue())}, not the stored value`);
      await page.getByRole('button', { name: /Genshin/ }).first().click(); await sleep(900);
      must(await page.getByText('Aether · 812345678').count() >= 1, 'the header does not show the nickname');
      await page.getByRole('button', { name: /Accounts/ }).click(); await sleep(500);
    });

    for (const [name, text, expect] of [
      ['over 40 characters', 'x'.repeat(41), /at most 40 characters/],
      ['an invisible character', 'a\u200Bb', /control or invisible/],
      ['a right-to-left override', '\u202Eevil', /control or invisible/]
    ]) {
      await check(`nickname: ${name} is refused and the field goes back`, async () => {
        await field.fill(text); await field.press('Enter'); await sleep(500);
        await page.getByText(expect).first().waitFor({ timeout: 3000 });
        must(await field.inputValue() === 'Aether', `the field kept ${JSON.stringify(await field.inputValue())}`);
      });
    }

    await check('nickname: Escape discards the edit without saving', async () => {
      await calls(page);
      await field.fill('Zed'); await field.press('Escape'); await sleep(400);
      must(await field.inputValue() === 'Aether', 'Escape did not restore the field');
      must((await saves()).length === 0, 'Escape still saved something');
    });

    await check('nickname: an empty one clears it', async () => {
      await field.fill(''); await field.press('Enter'); await sleep(500);
      await page.getByText('Nickname cleared.').first().waitFor({ timeout: 3000 });
      must(await field.inputValue() === '', 'the field is not empty');
      await page.getByRole('button', { name: /Genshin/ }).first().click(); await sleep(800);
      must(await page.getByText('812345678').first().isVisible(), 'the UID is no longer shown');
      must(await page.getByText('812345678 · 812345678').count() === 0, 'the UID is shown twice');
    });
    await check('nickname screens raised no page errors', async () => { must(errors.length === 0, errors[0]); });
    await browser.close();
  }
  {
    // A person upgrading: nicknames typed in the old, browser-side field.
    const { browser, page, errors } = await openBrowser({ width: 1240, height: 900, init: () => {
      localStorage.setItem('wishtory.prefs.v1', JSON.stringify({ aliases: {
        'star_rail|702468135': '  Old\u200B Nick  ',     // valid once the invisible character is stripped
        'genshin|812345678': 'Browser copy',              // the database already has Lumine: the database wins
        'genshin|000000000': 'Not saved yet'              // no such account right now: must be kept
      } }));
      let blank = true;
      window.__wishtoryMock = {
        list_accounts: async (_a, real) => (await real()).map((a) => (a.game === 'star_rail' && blank ? { ...a, nickname: '' } : a)),
        set_account_nickname: async (_a, real) => { blank = false; return real(); }
      };
    } });
    await page.goto(app.url); await page.waitForSelector('.shell'); await sleep(3000);
    await check('migration: old nicknames move into the database, and none is lost', async () => {
      const sent = (await calls(page)).filter((c) => c.cmd === 'set_account_nickname');
      must(sent.length === 1, `${sent.length} writes (the database one must win, so only Star Rail moves)`);
      must(sent[0].args.game === 'star_rail' && sent[0].args.nickname === 'Old Nick', `sent ${JSON.stringify(sent[0].args)}`);
      const left = await page.evaluate(() => JSON.parse(localStorage.getItem('wishtory.prefs.v1')).aliases);
      must(JSON.stringify(left) === JSON.stringify({ 'genshin|000000000': 'Not saved yet' }), `local storage still has ${JSON.stringify(left)}`);
      await page.getByRole('button', { name: /Accounts/ }).click(); await sleep(500);
      must(await page.getByLabel('Nickname for UID 702468135').inputValue() === 'Old Nick', 'the moved nickname is not shown');
      must(await page.getByLabel('Nickname for UID 812345678').inputValue() === 'Lumine', 'the database nickname was replaced');
    });
    await check('migration raised no page errors', async () => { must(errors.length === 0, errors[0]); });
    await browser.close();
  }
} finally {
  app.stop();
}

for (const [pass, name, detail] of results) console.log(`${pass ? 'PASS' : 'FAIL'}  ${name}${detail ? `  (${detail})` : ''}`);
const failed = results.filter((r) => !r[0]).length;
console.log(failed ? `\n${failed} of ${results.length} checks failed` : `\nAll ${results.length} checks passed`);
process.exit(failed ? 1 : 0);
