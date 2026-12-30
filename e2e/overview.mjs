// Checks the Overview in a real browser on the mock: what it says of every account, pictures that come late or never, a
// banner that ends, the keyboard, and one screen without scrolling in every window. Run `npm run e2e:overview`; checks.mjs
// says what else it understands.
import assert from 'node:assert/strict';
import { app, becomes, check, finish, later } from './checks.mjs';
import { atEverySize, misfits, SIZES, sleep } from './harness.mjs';

const GAMES = ['genshin', 'star_rail', 'zenless'];
const at = (game, more = {}) => ({ store: { 'wishtory.game': game }, ...more });

const strip = (page) => page.getByRole('tablist', { name: /^Banners of/ });
const pool = (page, name) => strip(page).getByRole('tab', { name: new RegExp(` ${name} `) });
const stage = (page) => page.getByRole('tabpanel').last();
/** Who stands on the chosen stage, by name. */
const who = (page) => stage(page).getByRole('heading', { level: 2 }).allTextContents();
/** What stands in each place of the chosen stage: the picture that is seen ("ui/UI_Gacha_AvatarImg_Danica.png"), or the letter of the emblem. */
const seen = (page) => stage(page).locator('.art').evaluateAll((all) => all.map((art) =>
  art.querySelector('.picture.visible img')?.src.split('/').slice(-2).join('/') ?? art.querySelector('.emblem')?.textContent.trim() ?? null));
const PEOPLE = ['ui/UI_Gacha_AvatarImg_Anastasya.png', 'ui/UI_Gacha_AvatarImg_Danica.png'];
const THINGS = ['ui/UI_Gacha_EquipIcon_Bow_Ullr.png', 'ui/UI_Gacha_EquipIcon_Claymore_Anchor.png'];
const words = (page) => stage(page).innerText();
const says = async (page, text) => { await stage(page).getByText(text).first().waitFor(); };
const saysNot = async (page, text) => assert.doesNotMatch(await words(page), text);
/** The numbers are there, so what is not on the page will not come either. */
const ready = (page) => stage(page).getByRole('img', { name: /pulls/ }).first().waitFor();
const openAccount = async (page, name) => {
  await page.getByRole('button', { name: 'Account', exact: false }).first().click();
  await page.getByRole('menuitemradio', { name: new RegExp(name) }).click();
};

check('the strip tells of every pool how far it is, whether the next one is guaranteed, and for how long it is on', { width: 1920, height: 1080 }, async (page) => {
  const tabs = () => strip(page).getByRole('tab').evaluateAll((all) => all.map((tab) => [
    tab.querySelector('[role=img]')?.getAttribute('aria-label'), ...tab.querySelector('.words').innerText.split('\n')].join(' | ').replace(/\d+ d (\d+ h )?left/, 'N left')));
  const told = {
    'Genshin Impact': ['61 of 90 pulls | Character | Guaranteed | N left', '33 of 80 pulls | Weapon | 75/25 | N left', '45 of 90 pulls | Standard | Always open', '12 of 90 pulls | Chronicled | No banner now'],
    'Honkai: Star Rail': ['78 of 90 pulls, in soft pity | Character | 50/50 | N left', '29 of 80 pulls | Light Cone | Guaranteed | N left', '7 of 90 pulls | Stellar | Always open',
      '0 of 90 pulls | Collaboration | 50/50', '0 of 80 pulls | Collaboration Light Cone | 75/25'], // nobody has named an end for those
    'Zenless Zone Zero': ['12 of 90 pulls | Exclusive | 50/50 | N left', '51 of 80 pulls | W-Engine | 75/25 | N left', '30 of 90 pulls | Standard | Always open', '8 of 80 pulls | Bangboo | Always open']
  };
  for (const [game, lines] of Object.entries(told)) {
    await page.getByRole('button', { name: game }).click();
    await becomes(tabs, lines);
  }
});

check('a pool that is chosen takes the stage, for each game its own, and is there again the next day', { width: 1360 }, async (page) => {
  assert.deepEqual(await who(page), ['Anastasya', 'Danica']);
  await pool(page, 'Weapon').click();
  await becomes(() => who(page), ['Silverdawn', 'Torrents of Spring']);
  await says(page, 'Next 5★ is a 75/25');
  await page.keyboard.press('Control+3');
  await becomes(() => who(page), ['Sunbringer', 'Robin']);
  await page.reload();
  await becomes(() => who(page), ['Sunbringer', 'Robin']);
  await page.keyboard.press('Control+1');
  await becomes(() => who(page), ['Silverdawn', 'Torrents of Spring']);
});

check('the line under the last ones says what their marks mean, and only those that are there', { width: 1360 }, async (page) => {
  /** The marks of the last ones, and those of the line, each with its colour; and what the line says. */
  const marks = () => stage(page).locator('.last').evaluate((last) => {
    const of = (where) => [...new Set([...last.querySelectorAll(`${where} svg`)].map((svg) => `${svg.querySelector('path').getAttribute('d')} ${getComputedStyle(svg).stroke}`))].sort();
    return { drawn: of('.row'), explained: of('.note'), says: [...last.querySelectorAll('.note > p:first-child, .mark')].map((one) => one.innerText).join(' ') };
  });
  for (const [game, name, says] of [
    ['Genshin Impact', 'Character', 'Pulls each took: lost 50/50, guaranteed'], ['Genshin Impact', 'Weapon', 'Pulls each took: won 75/25'],
    ['Genshin Impact', 'Standard', 'The ones before it, newest first'], ['Zenless Zone Zero', 'Exclusive', 'Pulls each took: won 50/50, lost, guaranteed']
  ]) {
    await page.getByRole('button', { name: game }).click();
    await pool(page, name).click();
    await becomes(async () => (await marks()).says, says);
    const { drawn, explained } = await marks();
    assert.deepEqual(explained, drawn);
    assert.equal(drawn.length, (says.match(/won|lost|guaranteed/g) ?? []).length);
  }
});

check('the saved pulls of an account give its chance, and only its own', { width: 1360 }, async (page) => {
  const field = stage(page).getByRole('spinbutton', { name: 'Pulls saved' });
  await says(page, 'Enter yours to see your chance');
  await says(page, '29 pulls make it certain');
  await field.fill('62');
  await says(page, '100% chance'); // it is guaranteed and soft pity is 13 pulls away
  await says(page, 'At least 33 to spare');
  await saysNot(page, /Enter yours/);
  // The dial shows how far they reach: from the 62nd pull on.
  const near = () => stage(page).locator('.dial path.near').evaluateAll((all) => all.map((path) => path.getAttribute('d').match(/M/g)?.length ?? 0));
  await becomes(near, [12, 17]);
  await field.fill('4');
  await becomes(near, [4, 0]);
  await says(page, '25 more make it certain');
  await field.fill('62');
  await pool(page, 'Weapon').click();
  await says(page, 'of the 5★ you chose');
  await openAccount(page, 'Aether');
  await says(page, 'Enter yours to see your chance');
  await openAccount(page, 'Lumine');
  await becomes(() => field.inputValue(), '62');
});

check('at the start nobody stands on the stage who has to leave it again', { width: 1360, mock: () => {
  // Who is on is known last, half a second after the numbers.
  window.__wishtoryMock = { get_banners: async (args, real) => { await new Promise((done) => { setTimeout(done, 500); }); return real(); } };
  const told = window.__told = [];
  const look = () => {
    const stage = document.querySelector('#pool-stage');
    if (stage) {
      const names = [...stage.querySelectorAll('h2')].map((name) => name.textContent).join(), note = [...stage.querySelectorAll('.last .note > p:first-child, .last .mark')].map((one) => one.innerText).join(' ');
      const emblem = [...stage.querySelectorAll('.emblem')].some((one) => one.checkVisibility({ opacityProperty: true }));
      const now = [names, note, emblem && 'an emblem'].filter(Boolean).join(' | ');
      if (now && now !== told.at(-1)) told.push(now);
    }
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
} }, async (page) => {
  await becomes(() => seen(page), PEOPLE);
  const note = 'Pulls each took: lost 50/50, guaranteed';
  assert.deepEqual(await page.evaluate(() => window.__told), [note, `Anastasya,Danica | ${note}`]);
});

// ---- Pictures ----

/** Notes at every frame which places on the stage are not covered by pictures and emblems, those that leave them included; and how much. */
const watch = (page) => page.evaluate(() => {
  const holes = window.__holes = [];
  window.__emblems = 0;
  const look = () => {
    window.__emblems += document.querySelectorAll('.stages .emblem').length;
    for (const art of document.querySelectorAll('#pool-stage .art')) {
      const place = art.getBoundingClientRect(), over = ({ left, right }) => Math.min(right, place.right) - Math.max(left, place.left) > place.width / 2;
      const all = [...document.querySelectorAll('.stages .art')].filter((one) => over(one.getBoundingClientRect())).flatMap((one) => [...one.querySelectorAll('.picture, .emblem')]);
      const covered = 1 - all.reduce((through, one) => { const { opacity, visibility } = getComputedStyle(one); return through * (visibility === 'hidden' ? 1 : 1 - Number(opacity)); }, 1);
      if (covered < 0.7) holes.push(`${art.closest('.face').textContent.trim()} at ${Math.round(performance.now())}: ${covered.toFixed(2)}`);
    }
    if (window.__holes === holes) requestAnimationFrame(look);
  };
  look();
});
const holes = (page) => page.evaluate(() => { const all = window.__holes; window.__holes = null; return all; });

/** A picture host that does not send the pictures that match `held`, and notes what it was asked for. */
const host = (held) => {
  const it = { held, asked: [], pictures: async (url) => { it.asked.push(url); while (it.held?.test(url)) await sleep(10); return true; } };
  return it;
};
const rightAndWhole = async (page, right) => {
  await becomes(() => seen(page), right);
  await becomes(() => stage(page).locator('.picture').evaluateAll((all) => all.map((one) => getComputedStyle(one).opacity)), right.map(() => '1'));
  assert.deepEqual(await holes(page), []);
  assert.equal(await page.evaluate(() => window.__emblems), 0, 'whoever comes back is not late');
};

/** From one pool to another and back: from one whose pictures stand elsewhere, and from one whose picture stands in the same place. */
const PAIRS = [['character', 'weapon', PEOPLE], ['standard', 'chronicled', ['ui/UI_Gacha_AvatarImg_Mona.png']]];
for (const [from, to, right] of PAIRS) {
  const next = host(to === 'weapon' ? /Gacha_EquipIcon/ : /AvatarImg_Mizuki/);
  check(`a picture that changes back before the next one has come is the right one and leaves no hole, ${to}`, { width: 1360, pictures: next.pictures, prefs: { poolOf: { genshin: from } } }, async (page) => {
    await becomes(() => seen(page), right);
    await sleep(400); // they have faded in
    await watch(page);
    const go = (name) => page.evaluate((one) => document.getElementById(`pool-stage-tab-${one}`).click(), name);
    await go(to);
    await sleep(100);
    await go(from);
    next.held = null;
    await rightAndWhole(page, right);
  });

  check(`a picture that changes back while the next one fades in is the right one and leaves no hole, ${to}`, { width: 1360, prefs: { poolOf: { genshin: from } } }, async (page) => {
    // The next ones are here already: for a picture that takes longer to come than anybody should wait the emblem stands in.
    for (const [name, there] of [[to, to === 'weapon' ? THINGS : ['ui/UI_Gacha_AvatarImg_Mizuki.png']], [from, right]]) {
      await page.evaluate((one) => document.getElementById(`pool-stage-tab-${one}`).click(), name);
      await becomes(() => seen(page), there);
      await sleep(400);
    }
    await watch(page);
    // Within the page, where the change can be held still in its middle for the click.
    const both = await page.evaluate(([from, to, count]) => new Promise((done) => {
      const tab = (pool) => document.getElementById(`pool-stage-tab-${pool}`), start = performance.now();
      const moving = () => [...document.querySelectorAll('.stages .picture')].flatMap((one) => one.getAnimations());
      tab(to).click();
      const look = () => {
        const all = moving(), fades = all.filter((one) => one.effect.getKeyframes().some((key) => 'opacity' in key)).length;
        if (fades < count && performance.now() - start < 5000) { requestAnimationFrame(look); return; }
        for (const one of all) { one.pause(); one.currentTime = 100; }
        tab(from).click();
        requestAnimationFrame(() => { for (const one of all) if (one.playState === 'paused') one.play(); done(fades); });
      };
      look();
    }), [from, to, 2 * right.length]);
    assert.equal(both, 2 * right.length, 'as many pictures leave as come');
    await rightAndWhole(page, right);
  });
}

check('the last picture stays until the next one has come, on a PC that stands still meanwhile too', { width: 1360, prefs: { poolOf: { genshin: 'standard' } } }, async (page) => {
  await becomes(() => seen(page), ['ui/UI_Gacha_AvatarImg_Mona.png']);
  await sleep(400);
  await watch(page);
  // Nothing is painted for longer than a change takes, from the moment on in which the next picture is told to come.
  await page.evaluate(() => {
    new MutationObserver((_, observer) => {
      if (!document.querySelector('#pool-stage .picture.visible img[src*=Mizuki]')) return;
      observer.disconnect();
      for (const until = performance.now() + 600; performance.now() < until;);
    }).observe(document.querySelector('#pool-stage'), { subtree: true, childList: true, attributes: true, attributeFilter: ['class'] });
    document.getElementById('pool-stage-tab-chronicled').click();
  });
  await becomes(() => seen(page), ['ui/UI_Gacha_AvatarImg_Mizuki.png']);
  await becomes(() => stage(page).locator('.picture').count(), 1); // and then it goes
  assert.deepEqual(await holes(page), []);
});

check('a picture that was here before leaves as slowly as any other', { width: 1360, prefs: { poolOf: { genshin: 'standard' } } }, async (page) => {
  await becomes(() => seen(page), ['ui/UI_Gacha_AvatarImg_Mona.png']);
  // Seen already when the page opens again, so it does not fade in. It still has to fade out.
  for (const name of ['History', 'Overview']) await page.getByRole('tab', { name, exact: true }).click();
  await becomes(() => seen(page), ['ui/UI_Gacha_AvatarImg_Mona.png']);
  await sleep(400);
  await watch(page);
  await page.evaluate(() => document.getElementById('pool-stage-tab-chronicled').click());
  await becomes(() => seen(page), ['ui/UI_Gacha_AvatarImg_Mizuki.png']);
  await becomes(() => stage(page).locator('.picture').count(), 1);
  assert.deepEqual(await holes(page), []);
});

check('a painting waits for the curve it melts along, and is not there without it', { width: 1360 }, async (page) => {
  let held = [];
  await page.route(/melt\/.*\.png/, (route) => (held && route.request().resourceType() === 'image' ? held.push(route) : route.continue()));
  await page.reload({ waitUntil: 'domcontentloaded' });
  await becomes(() => stage(page).locator('.emblem').count(), PEOPLE.length);
  assert.ok(held.length, 'the curves are files');
  assert.deepEqual(await seen(page), ['A', 'D']);
  const all = held;
  held = null;
  await Promise.all(all.map((route) => route.continue()));
  await becomes(() => seen(page), PEOPLE);
});

const people = host(/AvatarImg/);
check('a picture that was here before fades in like any other, and turns round where it is', { width: 1360 }, async (page) => {
  await settled(page);
  const visit = async (name) => { await pool(page, name).click(); await sleep(50); await settled(page); };
  await visit('Weapon');
  // Decoded already, it can be there before the browser has drawn anything in between.
  assert.deepEqual(await page.evaluate(async () => {
    const { decode } = HTMLImageElement.prototype, wait = (ms) => new Promise((done) => { setTimeout(done, ms); }), begins = [];
    HTMLImageElement.prototype.decode = async () => {};
    for (const [to, shape] of [['character', 'painting'], ['weapon', 'thing'], ['character', 'painting'], ['weapon', 'thing'], ['character', 'painting'], ['weapon', 'thing']]) {
      document.getElementById(`pool-stage-tab-${to}`).click();
      for (let i = 0; i < 300 && !document.querySelector(`#pool-stage .picture.visible.${shape}`); i++) await wait(0);
      const comes = document.querySelector(`#pool-stage .picture.visible.${shape}`);
      begins.push(comes !== null && Number(getComputedStyle(comes).opacity) < 1);
      await wait(400);
    }
    HTMLImageElement.prototype.decode = decode;
    return begins;
  }), Array(6).fill(true), 'each of them fades in');
  // These two stand in the same place.
  await visit('Chronicled');
  await visit('Standard');
  const seen = await page.evaluate(async () => {
    const frame = () => new Promise((done) => { requestAnimationFrame(done); }), place = document.querySelector('#pool-stage .art');
    const until = async (what, true_) => { for (let i = 0; !true_(); i++) { if (i > 300) throw new Error(`never: ${what}`); await frame(); } };
    const faded = (picture) => picture.getAnimations().filter((one) => one.playState !== 'finished' && one.effect.getKeyframes().some((key) => 'opacity' in key));
    const [was] = place.querySelectorAll('.picture');
    document.getElementById('pool-stage-tab-chronicled').click();
    const next = () => [...place.querySelectorAll('.picture.visible')].find((one) => one !== was);
    await until('the next picture comes', next);
    const comes = next();
    getComputedStyle(comes).opacity;
    // Both are held in the middle, and then the first pool is chosen again.
    await until('the last picture fades out', () => faded(was).length);
    for (const one of [...faded(was), ...faded(comes)]) { one.pause(); one.currentTime = 120; }
    const middle = Number(getComputedStyle(was).opacity);
    document.getElementById('pool-stage-tab-standard').click();
    await until('it comes back', () => was.matches('.visible') || !was.isConnected);
    getComputedStyle(was).opacity;
    return { middle, goesOnFrom: Number(faded(was).at(-1)?.effect.getKeyframes()[0].opacity ?? getComputedStyle(was).opacity) };
  });
  assert.ok(seen.middle > 0.05 && seen.middle < 0.95, `in the middle it is at ${seen.middle}`);
  assert.ok(Math.abs(seen.goesOnFrom - seen.middle) < 0.02, `it was at ${seen.middle} and goes on from ${seen.goesOnFrom}`);
});

/** Every picture that can be seen on the page: whose, where it stands, and how much of it is there. */
const standing = () => [...document.querySelectorAll('#page .picture')].flatMap((picture) => {
  let strength = 1;
  for (let e = picture; e?.id !== 'page'; e = e.parentElement) { const { opacity, visibility, display } = getComputedStyle(e); strength *= display === 'none' || visibility === 'hidden' ? 0 : Number(opacity); }
  const img = picture.querySelector('img'), { x, y, width } = img.getBoundingClientRect(), frame = picture.getBoundingClientRect();
  return strength > 0.02 ? [{ who: img.src.split('/').at(-1), x, y, width, left: frame.x, right: frame.right, top: frame.y, strength }] : [];
});
for (const [game, size, from, to] of [['genshin', [1440, 900], 'character', 'standard'], ['genshin', [2560, 1080], 'character', 'weapon'], ['genshin', [5120, 1440], 'character', 'weapon'], ['star_rail', [1080, 1920], 'character', 'weapon']]) {
  check(`nobody moves to leave: a picture melts where it stood, ${game} in ${size.join(' by ')}`, { ...at(game), width: size[0], height: size[1] }, async (page) => {
    await settled(page);
    const go = (name) => page.evaluate((one) => document.getElementById(`pool-stage-tab-${one}`).click(), name);
    for (const name of [to, from]) { await go(name); await sleep(400); await settled(page); }
    await page.evaluate(`window.__standing = ${standing}`);
    const same = (a, b) => a.who === b.who && ['x', 'y', 'width', 'left', 'right', 'top'].every((side) => Math.abs(a[side] - b[side]) <= 2);
    for (const name of [to, from]) {
      const before = await page.evaluate(() => window.__standing());
      await page.evaluate(() => { window.__frames = []; const look = () => { if (!window.__frames) return; window.__frames.push(window.__standing()); requestAnimationFrame(look); }; requestAnimationFrame(look); });
      await go(name);
      await sleep(600);
      const frames = await page.evaluate(() => { const all = window.__frames; window.__frames = null; return all; });
      await settled(page);
      const after = await page.evaluate(() => window.__standing());
      const strays = frames.flat().filter((one) => ![...before, ...after].some((other) => same(one, other)));
      assert.deepEqual([...new Set(strays.map(({ who: whose, x, y }) => `${whose} at ${Math.round(x)}, ${Math.round(y)}`))], [], `on the way to ${name}`);
      const changes = [...before.filter((one) => !after.some((other) => same(one, other))), ...after.filter((one) => !before.some((other) => same(one, other)))];
      assert.ok(changes.length > 1, 'somebody goes and somebody comes');
      const cut = changes.filter((one) => !frames.flat().some((other) => same(one, other) && other.strength > 0.05 && other.strength < 0.95));
      assert.deepEqual(cut.map(({ who: whose }) => whose), [], `each of them fades on the way to ${name}`);
    }
  });
}

check('nobody leaves who was not seen: the page opens without a trace of the place that waited', { width: 1360, init: () => {
  window.__left = [];
  const look = () => { for (const one of document.querySelectorAll('[data-leaves]')) window.__left.push(one.textContent.trim() || one.innerHTML.slice(0, 80)); requestAnimationFrame(look); };
  requestAnimationFrame(look);
} }, async (page) => {
  await settled(page);
  assert.deepEqual(await page.evaluate(() => [...new Set(window.__left)]), []);
});

check('whoever was here before is there at once when the game comes back', { width: 1360 }, async (page) => {
  await settled(page);
  const go = (name) => page.getByRole('button', { name }).click();
  await go('Honkai: Star Rail');
  await becomes(() => seen(page).then((all) => all.includes(PEOPLE[0])), false);
  await settled(page);
  await page.evaluate(() => {
    window.__first = null;
    const look = () => {
      const all = [...document.querySelectorAll('#pool-stage .picture.visible')].filter((one) => /Anastasya|Danica/.test(one.querySelector('img').src));
      if (all.length === 2) window.__first = all.map((one) => getComputedStyle(one).opacity); else requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await go('Genshin Impact');
  await becomes(() => page.evaluate(() => window.__first), ['1', '1']);
});

check('a change in the very moment the last one comes carries nobody off either', { width: 1360 }, async (page) => {
  await settled(page);
  const go = (name) => page.evaluate((one) => document.getElementById(`pool-stage-tab-${one}`).click(), name);
  for (const name of ['weapon', 'standard', 'character']) { await go(name); await sleep(300); await settled(page); }
  await page.evaluate(`window.__standing = ${standing}`);
  await go('weapon');
  await sleep(300);
  await settled(page);
  const things = await page.evaluate(() => window.__standing());
  await go('character');
  await sleep(300);
  await settled(page);
  const wrong = await page.evaluate((right) => new Promise((done) => {
    const found = [], tab = (one) => document.getElementById(`pool-stage-tab-${one}`).click();
    // As soon as they are there, before anything of them can be seen.
    const watching = new MutationObserver(() => {
      if (document.querySelectorAll('#pool-stage .picture.visible.thing').length < 2) return;
      watching.disconnect();
      // The one after them takes a while, in which the place shows what it has.
      const { decode } = HTMLImageElement.prototype;
      HTMLImageElement.prototype.decode = async function () { await new Promise((then) => { setTimeout(then, 150); }); return decode.call(this); };
      tab('standard');
    });
    watching.observe(document.querySelector('.stages'), { subtree: true, attributes: true, childList: true });
    tab('weapon');
    const start = performance.now(), look = () => {
      for (const one of window.__standing()) if (/EquipIcon/.test(one.who) && !right.some((other) => other.who === one.who && Math.abs(other.x - one.x) < 2 && Math.abs(other.width - one.width) < 2)) found.push(`${one.who} at ${Math.round(one.x)}`);
      if (performance.now() - start < 900) requestAnimationFrame(look); else done([...new Set(found)]);
    };
    requestAnimationFrame(look);
  }), things);
  assert.deepEqual(wrong, []);
  assert.deepEqual(await seen(page), ['ui/UI_Gacha_AvatarImg_Mona.png']);
});

check('nobody stands under the name of somebody else for long', { width: 1360, pictures: people.pictures, prefs: { poolOf: { genshin: 'weapon' } } }, async (page) => {
  await becomes(() => seen(page), THINGS);
  await sleep(400);
  await watch(page);
  const wrong = await page.evaluate(() => new Promise((done) => {
    const start = performance.now();
    document.getElementById('pool-stage-tab-character').click();
    const look = () => {
      // On the stage, and among those who leave it.
      const most = Math.max(0, ...[...document.querySelectorAll('.stages .picture')].map((one) => Number(getComputedStyle(one).opacity)));
      if (most < 0.5 || performance.now() - start > 5000) done(performance.now() - start); else requestAnimationFrame(look);
    };
    look();
  }));
  // Not longer than that, and not shorter: until then there is hope that somebody comes who can take the place.
  assert.ok(wrong > 400 && wrong < 750, `the weapons stood there for ${Math.round(wrong)} ms`);
  await becomes(() => who(page), ['Anastasya', 'Danica']);
  await becomes(() => seen(page), ['A', 'D']);
  people.held = null;
  await becomes(() => seen(page), PEOPLE);
  assert.deepEqual(await holes(page), []);
});

const nobody = host(/AvatarImg/);
check('who left stands no longer under other names when the pool changes again and again', { width: 1360, pictures: nobody.pictures, prefs: { poolOf: { genshin: 'weapon' } } }, async (page) => {
  await becomes(() => seen(page), THINGS);
  await sleep(400);
  // Two people come, then one, then two: places come, go and move while everybody is still waited for.
  const wrong = await page.evaluate(() => new Promise((done) => {
    const start = performance.now(), next = ['character', 'standard', 'character', 'standard'];
    const change = () => { document.getElementById(`pool-stage-tab-${next.shift()}`).click(); if (next.length) setTimeout(change, 180); };
    const look = () => {
      const most = Math.max(0, ...[...document.querySelectorAll('.stages .picture')].map((one) => Number(getComputedStyle(one).opacity)));
      if (most < 0.5 || performance.now() - start > 5000) done(performance.now() - start); else requestAnimationFrame(look);
    };
    change();
    look();
  }));
  assert.ok(wrong > 400 && wrong < 750, `the weapons stood there for ${Math.round(wrong)} ms`);
  nobody.held = null;
  await becomes(() => seen(page), ['ui/UI_Gacha_AvatarImg_Mona.png']);
});

check('a picture fades in on a page that does not measure where it stands either, also one that is decoded already', { width: 1360, query: '?gallery' }, async (page) => {
  const place = page.locator('.arts .art').first();
  await becomes(() => place.locator('.picture.visible').count(), 1);
  const begins = await place.evaluate(async (art) => {
    const next = [...document.querySelectorAll('button')].find((one) => one.innerText === 'Show the next one'), wait = (ms) => new Promise((done) => { setTimeout(done, ms); });
    const shown = () => art.querySelector('.picture.visible img')?.src;
    /** Goes on to the next one, and answers what can be seen of the picture in the moment it comes. */
    const step = async () => {
      const was = shown();
      next.click();
      for (let i = 0; !shown() || shown() === was; i++) { if (i > 1000) throw new Error(`nobody came after ${was}`); await wait(0); }
      return Number(getComputedStyle(art.querySelector('.picture.visible')).opacity);
    };
    // Once round everybody, holding on to the first ones, so that they are there already when they come again.
    const first = art.ariaLabel, held = [];
    for (let i = 0; i < 6; i++) { held.push(Object.assign(new Image(), { referrerPolicy: 'no-referrer', src: shown() })); await step(); }
    while (art.ariaLabel !== first) { next.click(); await wait(20); }
    await Promise.all(held.map((one) => one.decode()));
    await wait(600);
    const { decode } = HTMLImageElement.prototype, begins = [];
    HTMLImageElement.prototype.decode = async () => {};
    for (const { src } of held.slice(1)) { begins.push(await step() < 1 && shown() === src); await wait(400); }
    HTMLImageElement.prototype.decode = decode;
    return begins;
  });
  assert.deepEqual(begins, Array(5).fill(true));
});

const first = host(/AvatarImg_Danica/);
check('what is on the stage comes first, and then the pictures of the other pools before anybody asks for them', { width: 1360, pictures: first.pictures }, async (page) => {
  const large = () => first.asked.filter((url) => /Gacha_/.test(url)).map((url) => url.split('/').pop());
  await becomes(async () => (await seen(page))[0], PEOPLE[0]);
  await sleep(500);
  assert.deepEqual([...new Set(large())].sort(), PEOPLE.map((one) => one.split('/').pop()).sort());
  first.held = null;
  await becomes(async () => { const before = first.asked.length; await sleep(400); return first.asked.length === before; }, true);
  first.held = /Gacha_/; // what has not come by now does not come
  for (const [name, there] of [['Weapon', THINGS], ['Standard', ['ui/UI_Gacha_AvatarImg_Mona.png']], ['Character', PEOPLE]]) {
    await pool(page, name).click();
    await becomes(() => seen(page), there);
  }
});

check('without the picture host the page stands on initials, and asks nobody twice', { width: 1360, pictures: false }, async (page) => {
  await becomes(() => seen(page), ['A', 'D']);
  assert.deepEqual(await misfits(page, { oneScreen: true }), []);
  const asked = [];
  page.on('request', (request) => { if (/enka|githubusercontent|hoyoverse/.test(request.url())) asked.push(request.url()); });
  await pool(page, 'Standard').click();
  await becomes(() => seen(page), ['M']);
  // Every portrait has tried all that it knows.
  await becomes(async () => { const before = asked.length; await sleep(300); return asked.length === before; }, true);
  asked.length = 0;
  await pool(page, 'Character').click();
  await becomes(() => seen(page), ['A', 'D']);
  assert.deepEqual(asked, []);
});

check('one picture that is refused gives way to the next best, and no others to it', { width: 1360, pictures: (url) => !/AvatarImg_Danica/.test(url) }, async (page) => {
  await becomes(() => seen(page), [PEOPLE[0], 'full/danica.png']);
  assert.deepEqual(await misfits(page, { oneScreen: true }), []);
});

// Where the wiki has no picture of a W-Engine, or cannot be reached, Enka's small one stands there.
const engines = { width: 1360, ...at('zenless'), prefs: { poolOf: { zenless: 'weapon' } }, pictures: (url) => !/hoyoverse/.test(url) };
/** How much of each print on the stage has ink, from 0 to 1. */
const ink = (page) => stage(page).locator('.picture.visible canvas').evaluateAll((all) => all.map((canvas) => {
  const { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
  return data.filter((v, i) => i % 4 === 3 && v > 0).length / (canvas.width * canvas.height);
}));
check('a small picture is not stretched: it stands in front of a print of itself that is sharp at every size', engines, async (page) => {
  const prints = async () => { const all = await ink(page); return all.length === 2 && all.every((share) => share > 0.1 && share < 0.95); };
  await becomes(prints, true);
  for (const [width, height] of [[1360, 900], [2560, 1440]]) {
    await page.setViewportSize({ width, height });
    await becomes(() => stage(page).locator('.picture canvas').evaluateAll((all) => all.every((one) => one.width === Math.round(one.clientWidth * devicePixelRatio))), true);
    assert.equal(await prints(), true);
    const large = await stage(page).locator('.picture.visible img').evaluateAll((all) => Math.max(...all.map((img) => img.clientWidth / img.naturalWidth)));
    assert.ok(large <= 2, `it is shown at ${large.toFixed(1)} times its size`);
  }
});

check('the print of a small picture leaves with it', engines, async (page) => {
  await settled(page);
  await sleep(250); // they have faded in
  const left = await page.evaluate(() => new Promise((done) => {
    document.getElementById('pool-stage-tab-standard').click();
    const start = performance.now();
    const look = () => {
      const all = [...document.querySelectorAll('.stages > [data-leaves] canvas')];
      if (all.length < 2 && performance.now() - start < 3000) { requestAnimationFrame(look); return; }
      done(all.map((canvas) => canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data.some((v, i) => i % 4 === 3 && v > 0)));
    };
    look();
  }));
  assert.deepEqual(left, [true, true]);
});

check('a small picture whose colours cannot be read has the emblem behind it', { ...engines, mock: () => {
  CanvasRenderingContext2D.prototype.getImageData = () => { throw new DOMException('The canvas has been tainted by cross-origin data.', 'SecurityError'); };
} }, async (page) => {
  await becomes(async () => (await seen(page)).every((one) => /^zzz\/Weapon_S_\d+\.png$/.test(one)), true);
  await becomes(() => stage(page).locator('.emblem').count(), 2);
  // The small icons beside them are canvases, each as soon as its copy is made.
  await becomes(() => stage(page).locator('.icon').evaluateAll((all) => all.length > 0 && all.every((icon) => icon.querySelector('canvas'))), true);
  assert.equal(await stage(page).locator('.picture canvas').count(), 0);
});

// ---- Time ----

check('a banner that ends while the page is open leaves the stage, and the next one takes it', {
  width: 1920, height: 1080,
  mock: () => {
    // Everything on for characters ends six seconds after the page opened. Somebody follows, and two seconds later is over too.
    const second = (from) => new Date(Math.ceil((window.__opened + from) / 1000) * 1000).toISOString();
    window.__opened = Date.now();
    window.__wishtoryMock = { get_banners: async (args, real) => {
      const list = await real(), now = Date.now(), [next] = list.banners.filter((b) => b.pool === 'character' && Date.parse(b.start) > now);
      const last = list.banners.filter((b) => b.pool === 'character' && b !== next).at(-1);
      list.banners = list.banners.filter((b) => b.pool !== 'character' || (Date.parse(b.start) <= now && now < Date.parse(b.end)));
      for (const b of list.banners) if (b.pool === 'character') b.end = second(5000);
      list.banners.push({ ...last, id: 'follows', name: 'Follows', featured_5: last.featured_5.slice(0, 1), start: second(6000), end: second(9000) });
      return list;
    } };
  }
}, async (page) => {
  assert.deepEqual(await who(page), ['Anastasya', 'Danica']);
  const places = () => strip(page).getByRole('tab').evaluateAll((all) => all.map((tab) => [tab.offsetLeft, tab.offsetWidth].join())), before = await places();
  await says(page, /^under a minute left|^1 m left|^0 m left/);
  await says(page, /^Next comes .*, in under a minute$/);
  await becomes(async () => (await who(page)).length, 1); // the one who follows
  await says(page, 'Follows');
  await pool(page, 'Character').getByText('No banner now').waitFor();
  assert.deepEqual(await places(), before, 'no tab moves away from the pointer');
  await says(page, 'Your last 5★ here, after 67 pulls');
  await says(page, 'The ones before it:');
  await saysNot(page, / left$/m);
});

// ---- Late, wrong and missing answers ----

/** Notes every state in which the page mixes one game with another. */
const watchGames = (page) => page.evaluate(() => {
  const pools = { 'Genshin Impact': 'Weapon', 'Honkai: Star Rail': 'Light Cone', 'Zenless Zone Zero': 'W-Engine' };
  const people = { 'Genshin Impact': ['Anastasya', 'Danica'], 'Honkai: Star Rail': ['Aeon ★ Aha', 'Acheron', 'Dan Heng • Imbibitor Lunae', 'Jing Yuan'], 'Zenless Zone Zero': ['Sunbringer', 'Robin'] };
  const counts = { 'Genshin Impact': '61', 'Honkai: Star Rail': '78', 'Zenless Zone Zero': '12' };
  const mixed = window.__mixed = [];
  const look = () => {
    const list = document.querySelector('#page [role=tablist]'), game = list?.getAttribute('aria-label').replace('Banners of ', '');
    if (game) {
      const second = list.querySelectorAll('[role=tab]')[1]?.querySelector('b')?.textContent;
      if (second && second !== pools[game]) mixed.push(`${game} has the pool ${second}`);
      for (const name of document.querySelectorAll('#pool-stage h2')) {
        const text = name.textContent.replaceAll('\u00a0', ' ');
        if (!people[game].includes(text)) mixed.push(`${text} stands on the stage of ${game}`);
      }
      const dial = document.querySelector('#pool-stage [role=img][aria-label*=": "]')?.getAttribute('aria-label').match(/: (\d+) of/)?.[1];
      if (dial && dial !== counts[game]) mixed.push(`${game} has the dial at ${dial}`);
    }
    if (window.__mixed === mixed) requestAnimationFrame(look);
  };
  look();
});

check('how long a banner still runs is said together with the day and the time on the clock of this PC', { width: 1360 }, async (page) => {
  const [, days, hours, day, time] = (await words(page)).match(/(\d+) d (\d+) h left\s+until \w{3}, (\w{3} \d+), (\d\d:\d\d)/) ?? [];
  assert.ok(day, await words(page));
  const { now, year } = await page.evaluate(() => ({ now: Date.now(), year: new Date().getFullYear() }));
  const left = await page.evaluate((text) => new Date(text).getTime(), `${day}, ${year} ${time}`) - now, told = (days * 24 + Number(hours)) * 3_600_000;
  const over = (left < 0 ? await page.evaluate((text) => new Date(text).getTime(), `${day}, ${year + 1} ${time}`) - now : left) - told;
  assert.ok(over > -60_000 && over < 3_660_000, `${days} d ${hours} h is not until ${day}, ${time}`);
});

check('games that are changed quickly while everything is late never mix', { width: 1360, query: '?slow=1', pictures: async () => { await sleep(400); return true; } }, async (page) => {
  await watchGames(page);
  for (const [key, wait] of [[2, 60], [3, 40], [1, 250], [3, 600], [2, 20], [1, 700], [2, 100], [3, 0]]) { await page.keyboard.press(`Control+${key}`); await sleep(wait); }
  await becomes(() => who(page), ['Sunbringer', 'Robin']);
  await says(page, 'Next S-Rank is a 50/50');
  await becomes(async () => (await seen(page)).every((one) => /^zzz\/IconRole\d+\.png$/.test(one)), true);
  assert.deepEqual([...new Set(await page.evaluate(() => { const all = window.__mixed; window.__mixed = null; return all; }))], []);
});

const broken = (cmd) => `window.__wishtoryMock = { ${cmd}: () => { throw { code: 'database', message: 'The database is locked.' }; } };`;

check('when the numbers cannot be read, who is on has the stage, and trying again brings them', { width: 1360, mock: broken('get_pity') }, async (page) => {
  await page.getByRole('group').getByText('The database is locked.').waitFor();
  assert.deepEqual(await who(page), ['Anastasya', 'Danica']);
  assert.equal(await stage(page).locator('.skeleton').count(), 0); // nothing is on its way
  assert.deepEqual(await misfits(page, { oneScreen: true }), []);
  await page.evaluate(() => { window.__wishtoryMock = {}; });
  await page.getByRole('button', { name: 'Try again' }).click();
  await says(page, 'Next 5★ is guaranteed');
});

check('when the banners cannot be read, the last ones that came stand on the stage', { width: 1360, mock: broken('get_banners') }, async (page) => {
  await page.getByRole('group').getByText('The database is locked.').waitFor();
  await says(page, 'Your last 5★ here, after 67 pulls');
  await saysNot(page, /No banner now| left/); // that is not known
  assert.doesNotMatch(await strip(page).innerText(), /No banner now| left/);
  assert.deepEqual(await misfits(page, { oneScreen: true }), []);
});

// ---- No more than the saved pulls prove ----

check('an account that begins in the middle of a run says so and promises nothing', { width: 1360 }, async (page) => {
  await openAccount(page, 'Aether');
  await pool(page, 'Weapon').click();
  await says(page, 'Not known yet if the next 5★ is guaranteed');
  await stage(page).getByRole('img', { name: /at least 14 of 80 pulls/i }).waitFor();
  await says(page, 'Soft pity in 49 at most');
  await stage(page).getByText(/^Did you pull before \w{3}\s\d+(, \d{4})?\?/).waitFor();
  await says(page, 'No 5★ from here is saved yet.');
  await pool(page, 'Weapon').getByText('Not known yet').waitFor();
  await stage(page).getByRole('spinbutton').fill('60');
  await stage(page).getByText(/chance$/).waitFor();
  await stage(page).getByRole('button', { name: 'How sure?' }).click(); // the chance says what it stands on
  await page.getByText(/at least|may|not known/i).first().waitFor();
});

check('an account with missing pulls says that they are missing', { width: 1360, ...at('zenless') }, async (page) => {
  await openAccount(page, 'Wise');
  await says(page, 'Not known yet if the next S-Rank is guaranteed');
  await says(page, 'Some of your pulls here are missing, so only the ones after them are counted.');
  await saysNot(page, /Next S-Rank is|Did you pull|Take it back/); // the pulls show it themselves, so nobody is asked
  await stage(page).getByRole('button', { name: 'Import a file' }).click();
  await becomes(() => page.locator('#page h2').first().textContent(), 'Bring your history in');
});

check('what only the person can know is asked once, holds for every pool, and is taken back at the same place', { width: 1360, ...at('star_rail') }, async (page) => {
  await openAccount(page, 'Caelus');
  const button = (name) => stage(page).getByRole('button', { name }), none = button('I made no pulls in that time');
  const dial = () => stage(page).getByRole('img', { name: /of 90 pulls/ }).first().getAttribute('aria-label');
  const asked = /^Did you pull between \w{3}\s\d+(, \d{4})?\sand \w{3}\s\d+(, \d{4})?\?/;
  await stage(page).getByText(asked).waitFor();
  const before = await dial();
  assert.match(before, /at least \d+ of 90/i);
  await none.click();
  await says(page, 'Next 5★ is guaranteed');
  await becomes(async () => /: 41 of 90 pulls/.test(await dial()), true);
  await says(page, /^You said you made no pulls between /);
  await saysNot(page, /at most|may be missing|Not known yet if/);
  // One answer is enough for the account.
  await pool(page, 'Stellar').click();
  await becomes(() => none.count(), 0);
  await pool(page, 'Character').click();
  // By keyboard: the place that was pressed has another button now, and focus is on it.
  const focused = () => page.evaluate(() => document.activeElement.textContent.trim());
  await button('Take it back').focus();
  await page.keyboard.press('Enter');
  await stage(page).getByText(asked).waitFor();
  await becomes(focused, 'I made no pulls in that time');
  await becomes(dial, before);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await says(page, /^Pulls between .* are missing, so only later ones are counted\.$/);
  await becomes(focused, 'Import a file');
  assert.equal(await dial(), before);
  assert.equal(await none.count(), 0);
  assert.deepEqual((await page.evaluate(() => window.__wishtoryCalls.filter(({ cmd }) => cmd === 'answer_gap').map(({ args }) => args.missing))), ['nothing', null, 'something']);
});

check('an answer about a time that is no longer right says so, and the question stands again', { width: 1360, ...at('star_rail'), mock: () => {
  window.__wishtoryMock = { answer_gap: () => { throw { code: 'other', message: 'Something has been saved meanwhile.' }; } };
} }, async (page) => {
  await openAccount(page, 'Caelus');
  await stage(page).getByRole('button', { name: 'I made no pulls in that time' }).click();
  await page.getByText('Something has been saved meanwhile.').waitFor();
  await stage(page).getByText(/^Did you pull between /).waitFor();
});

check('a rank is never broken over two lines', { ...at('zenless'), width: 1280, height: 720 }, async (page) => {
  await openAccount(page, 'Wise');
  await stage(page).getByRole('spinbutton', { name: 'Pulls saved' }).fill('40');
  await says(page, /% chance/);
  const broken = () => stage(page).evaluate((all) => {
    const text = document.createTreeWalker(all, NodeFilter.SHOW_TEXT), range = document.createRange(), found = [];
    while (text.nextNode()) for (const { index, 0: rank } of text.currentNode.data.matchAll(/[SAB]-Rank/g)) {
      range.setStart(text.currentNode, index);
      range.setEnd(text.currentNode, index + rank.length);
      if (new Set([...range.getClientRects()].map((line) => Math.round(line.top))).size > 1) found.push(text.currentNode.data);
    }
    return found;
  });
  for (const [width, height] of [[960, 1008], [1100, 700], [1280, 720]]) {
    await page.setViewportSize({ width, height });
    await settled(page);
    assert.deepEqual(await broken(), [], `${width} by ${height}`);
  }
});

check('somebody without an account sees who is on and how to begin', { width: 1360, query: '?accounts=0' }, async (page) => {
  await says(page, 'See how close your next 5★ is');
  assert.deepEqual((await who(page)).slice(0, 2), ['Anastasya', 'Danica']);
  assert.equal(await strip(page).getByRole('img', { name: /pulls/ }).count(), 0); // no counter for nobody
  await saysNot(page, /guaranteed|pity|chance/i);
  await stage(page).getByRole('button', { name: 'Refresh from Genshin' }).waitFor();
  await stage(page).getByRole('button', { name: 'Use a history link' }).click();
  await page.getByRole('dialog').waitFor();
});

for (const [who, query] of [['somebody without an account', '?accounts=0'], ['an account without a pull', '?pulls=0']]) {
  check(`${who} can bring pulls from a file or from a cloud backup`, { width: 1360, query }, async (page) => {
    for (const way of ['Import a file', 'restore a cloud backup']) {
      await stage(page).getByRole('button', { name: way }).click();
      await page.getByRole('tab', { name: 'Import and export', selected: true }).waitFor();
      await page.getByRole('tab', { name: 'Overview' }).or(page.getByRole('button', { name: 'Genshin Impact' })).first().click();
    }
  });
}

check('somebody without an account sees the pool beside by its name, and nothing that never comes', { width: 2560, height: 1080, query: '?accounts=0' }, async (page) => {
  const beside = page.getByRole('region', { name: 'Weapon Event Wish' });
  await beside.getByRole('button', { name: 'Weapon Event Wish' }).waitFor();
  assert.deepEqual(await beside.getByRole('heading', { level: 3 }).allTextContents(), ['Silverdawn', 'Torrents of Spring']);
  assert.equal(await page.locator('#page .skeleton').count(), 0);
});

check('an account without a pull is told so by its name', { width: 1360, query: '?pulls=0' }, async (page) => {
  await says(page, 'Lumine has no saved pulls yet');
  await saysNot(page, /guaranteed|soft pity/i);
});

check('one pull is one pull', { width: 1360, query: '?pulls=1' }, async (page) => {
  await stage(page).getByRole('img', { name: /1 of 90 pulls/ }).waitFor();
  await says(page, 'No 5★ from here is saved yet.');
  await saysNot(page, /undefined|NaN|null/);
});

check('a pool that gave nothing yet says so on one line', { width: 1440, height: 900, query: '?pulls=1' }, async (page) => {
  for (const [game, rank] of [['Genshin Impact', '5★'], ['Honkai: Star Rail', '5★'], ['Zenless Zone Zero', 'S-Rank']]) {
    await page.getByRole('button', { name: game }).click();
    await says(page, `No ${rank} from here is saved yet.`);
    const lines = await stage(page).locator('.last').evaluate((sentence) => {
      const words = document.createRange();
      words.selectNodeContents(sentence);
      return words.getBoundingClientRect().height / parseFloat(getComputedStyle(sentence).fontSize);
    });
    assert.ok(lines < 2, `${game}: it is ${lines.toFixed(1)} times as high as its letters`);
  }
});

check('fifty thousand pulls are there at once', { width: 1920, height: 1080, query: '?pulls=50000' }, async (page) => {
  await ready(page);
  await stage(page).getByRole('spinbutton').fill('80');
  await stage(page).getByText(/chance$/).waitFor();
  for (const name of ['Weapon', 'Standard', 'Chronicled', 'Character']) {
    await pool(page, name).click();
    await becomes(() => pool(page, name).getAttribute('aria-selected'), 'true');
    await ready(page);
  }
  assert.deepEqual(await misfits(page, { oneScreen: true }), []);
});

// ---- No standstill ----

// A change of game has the time of one frame, and what takes longer is seen as a jerk. Milliseconds depend on the PC, so these hold
// on to what makes it fit.
/** Goes to the game with this key and waits until its page has its numbers and the last one is gone. */
const enter = async (page, key) => {
  await page.keyboard.press(`Control+${key}`);
  await becomes(() => page.evaluate(() => document.documentElement.dataset.move ?? null), null);
  await ready(page);
};
for (const [pictures, how] of [[undefined, ''], [false, ', also where emblems stand for the pictures']]) {
  check(`a change of game has little to build${how}`, { width: 2560, height: 1080, pictures }, async (page) => {
    for (const key of [2, 3, 1]) {
      await enter(page, key);
      if (pictures === false) await becomes(async () => (await seen(page)).every((one) => /^\p{L}$/u.test(one)), true);
      const all = await page.locator('#page *').count();
      assert.ok(all < 325, `${GAMES[key - 1]} has ${all} elements`); // about 25 of them for each pool of the strip, and Star Rail has five
    }
  });
}

check('a game that was open before sets the names of its people once', { width: 1366, height: 768 }, async (page) => {
  await enter(page, 2);
  const size = () => stage(page).locator('.figures').evaluate((e) => e.style.getPropertyValue('--name-size'));
  await becomes(size, 'var(--size-h3)'); // four beside each other: smaller than their page would have them
  await enter(page, 1);
  await page.evaluate(() => {
    window.__set = [];
    new MutationObserver((all) => window.__set.push(...all.filter(({ target }) => target.matches('.figures')).map(({ target }) => target.style.getPropertyValue('--name-size'))))
      .observe(document.body, { subtree: true, attributes: true, attributeFilter: ['style'] });
  });
  await enter(page, 2);
  await becomes(size, 'var(--size-h3)');
  await sleep(200);
  assert.deepEqual(await page.evaluate(() => window.__set), []);
});

check('nothing of the page is drawn with a gradient, for which the graphics card would build a program first', { width: 2560, height: 1080, mock: () => {
  window.__wishtoryMock = { get_pity: async (args, real) => { await new Promise((done) => { setTimeout(done, 1500); }); return real(); } };
} }, async (page) => {
  // The tabs and what has a cut corner are drawn by the shell.
  const gradients = () => page.locator('#page *').evaluateAll((all) => all.filter((e) => !e.closest('.cut, [role=tab]')).flatMap((e) => ['', '::before', '::after']
    .filter((part) => { const { backgroundImage, maskImage } = getComputedStyle(e, part); return /gradient/.test(backgroundImage + maskImage); }).map((part) => e.className + part)));
  for (const game of GAMES) {
    await page.evaluate((chosen) => { localStorage.setItem('wishtory.game', chosen); }, game);
    await page.reload();
    await page.locator('#pool-stage .skeleton').first().waitFor();
    assert.deepEqual(await gradients(), []);
    await ready(page);
    await becomes(async () => (await seen(page)).every((one) => one?.includes('/')), true); // everybody's picture is there
    assert.deepEqual(await gradients(), []);
  }
});

check('a picture is on a layer of its own, and not painted before it is decoded', { width: 1360, pictures: async () => { await sleep(600); return true; } }, async (page) => {
  const looks = () => stage(page).locator('.picture').evaluateAll((all) => all.map((one) => { const { visibility, willChange } = getComputedStyle(one); return `${visibility} ${willChange}`; }));
  await becomes(looks, ['hidden opacity', 'hidden opacity']);
  await becomes(() => seen(page), PEOPLE);
  assert.deepEqual(await looks(), ['visible opacity', 'visible opacity']);
});

check('the pictures of the last game are held on to, so that nothing has to take them apart', { width: 1360 }, async (page) => {
  await becomes(() => seen(page), PEOPLE);
  await page.keyboard.press('Control+3');
  await becomes(() => who(page), ['Sunbringer', 'Robin']);
  const devtools = await page.context().newCDPSession(page);
  // The page that was left can still be there as a whole, with its pictures in it. That does not count: it goes at any moment.
  const alive = async () => {
    await devtools.send('HeapProfiler.collectGarbage');
    const { result: { objectId: prototypeObjectId } } = await devtools.send('Runtime.evaluate', { expression: 'HTMLImageElement.prototype' });
    const { objects: { objectId } } = await devtools.send('Runtime.queryObjects', { prototypeObjectId });
    const { result: { value } } = await devtools.send('Runtime.callFunctionOn', { objectId, returnByValue: true, functionDeclaration: 'function () { return this.filter((image) => !image.parentElement).map((image) => image.src.split("/").slice(-2).join("/")); }' });
    return PEOPLE.filter((one) => value.includes(one));
  };
  await becomes(alive, PEOPLE);
});

// ---- Keyboard, screen reader, no animations ----

const focused = (page) => page.evaluate(() => document.activeElement.id || document.activeElement.textContent.trim() || document.activeElement.tagName);
const ring = (page) => page.evaluate(() => { const { outlineStyle, outlineWidth, boxShadow } = getComputedStyle(document.activeElement); return (outlineStyle !== 'none' && parseFloat(outlineWidth) >= 2) || boxShadow !== 'none'; });

check('the keyboard alone reaches every pool, the chance and the stages beside', { width: 2560, height: 1080 }, async (page) => {
  await becomes(() => page.locator('#page section').count(), 1);
  for (let i = 0; i < 30 && await focused(page) !== 'pool-stage-tab-character'; i++) await page.keyboard.press('Tab');
  assert.equal(await focused(page), 'pool-stage-tab-character');
  assert.ok(await ring(page), 'the tab that has focus shows it');
  await page.keyboard.press('ArrowRight');
  await becomes(() => who(page), ['Silverdawn', 'Torrents of Spring']);
  assert.equal(await focused(page), 'pool-stage-tab-weapon');
  await page.keyboard.press('End');
  await pool(page, 'Chronicled').and(page.locator('[aria-selected=true]')).waitFor();
  await page.keyboard.press('Home');
  await becomes(() => who(page), ['Anastasya', 'Danica']);
  await page.keyboard.press('Tab');
  await page.keyboard.type('62');
  assert.ok(await ring(page), 'the number that has focus shows it');
  await says(page, '100% chance');
  // On from there to the stage beside. Choosing it takes its place away, so focus goes to its tab.
  for (let i = 0; i < 10 && await focused(page) !== 'Weapon Event Wish'; i++) await page.keyboard.press('Tab');
  assert.ok(await ring(page), 'the name of the stage beside shows focus');
  await page.keyboard.press('Enter');
  await becomes(() => who(page), ['Silverdawn', 'Torrents of Spring']);
  await becomes(() => focused(page), 'pool-stage-tab-weapon');
});

check('a stage beside the chosen one is chosen by clicking anywhere on it', { width: 2560, height: 1080 }, async (page) => {
  const beside = page.getByRole('region', { name: 'Weapon Event Wish' });
  const { x, y, width, height } = await beside.boundingBox();
  await page.mouse.click(x + width / 2, y + height * 0.4); // on its pictures
  await becomes(() => who(page), ['Silverdawn', 'Torrents of Spring']);
  // Whatever answers for itself there still does.
  await openAccount(page, 'Aether');
  await pool(page, 'Character').click();
  await beside.getByRole('button', { name: 'Why?' }).click();
  await page.getByText(/No 5★ is saved here yet/).waitFor();
  assert.deepEqual(await who(page), ['Anastasya', 'Danica']);
});

/** How far everybody on the page leans, in px: "4.1,3.2". */
const leaning = (page) => page.locator('#page .place').evaluateAll((all) => all.map((one) => {
  const [x = 0, y = 0] = getComputedStyle(one).translate.split(' ').map((far) => parseFloat(far) || 0);
  return [x, y].map((far) => Math.round(far * 10) / 10).join();
}));
check('the art leans toward the pointer, comes to rest, and nothing else is worked out for it', { width: 2560, height: 1080, ...at('zenless') }, async (page) => {
  await settled(page);
  await page.mouse.move(1280, 540);
  await becomes(async () => [...new Set(await leaning(page))], ['0,0']);
  await sleep(1200); // the dial is full
  const devtools = await page.context().newCDPSession(page), events = [];
  devtools.on('Tracing.dataCollected', ({ value }) => events.push(...value));
  await devtools.send('Tracing.start', { transferMode: 'ReportEvents', traceConfig: { includedCategories: ['devtools.timeline'] } });
  for (let i = 1; i <= 40; i++) { await page.mouse.move(1280 + i * 31.9, 540 + i * 13.4); await sleep(8); }
  await becomes(async () => [...new Set(await leaning(page))], ['6,6']);
  const traced = new Promise((done) => { devtools.once('Tracing.tracingComplete', done); });
  await devtools.send('Tracing.end');
  await traced;
  const counts = events.filter((one) => one.name === 'UpdateLayoutTree').map((one) => one.args.elementCount ?? 0);
  assert.ok(Math.max(...counts) < 30, `the styles of ${Math.max(...counts)} elements are worked out for one move`);
  // At rest nothing runs any more.
  await sleep(300);
  assert.equal(await page.evaluate(() => new Promise((done) => {
    let writes = 0;
    const watching = new MutationObserver((all) => { writes += all.length; });
    watching.observe(document.querySelector('#page'), { subtree: true, attributes: true, attributeFilter: ['style'] });
    setTimeout(() => { watching.disconnect(); done(writes); }, 300);
  })), 0);
  await page.evaluate(() => document.dispatchEvent(new PointerEvent('pointerleave')));
  await becomes(async () => [...new Set(await leaning(page))], ['0,0']);
});

/** Changes to a pool of two things, and tells what is on its way and how many pictures there are in the frame in which both have come. */
const firstFrame = (page, to, how) => page.evaluate(([to, how]) => new Promise((done) => {
  const tab = document.getElementById(`pool-stage-tab-${to}`);
  if (how === 'click') tab.click();
  else { tab.previousElementSibling.focus(); tab.previousElementSibling.dispatchEvent(new KeyboardEvent('keydown', { key: how, bubbles: true, cancelable: true })); }
  const look = () => {
    if (document.querySelectorAll('#pool-stage .picture.visible.thing').length < 2) { requestAnimationFrame(look); return; }
    requestAnimationFrame(() => done({
      moving: document.getAnimations().filter((one) => one.playState === 'running').map((one) => one.effect.target).filter((what) => how === 'click' || what.closest('.stages')).map((what) => what.className),
      pictures: document.querySelectorAll('.stages .picture').length // nobody is left who leaves
    }));
  };
  look();
}), [to, how]);

/** Notes which numbers the chosen dial shows, one after the other, with the first and the last frame of each. */
const noteDial = () => {
  window.dial = [];
  const look = (now) => {
    const lit = [...document.querySelectorAll('#pool-stage .dial[role=img] path.lit')].map((path) => path.getAttribute('d')?.match(/M/g)?.length ?? 0);
    const sum = lit.reduce((all, one) => all + one, 0), last = window.dial.at(-1);
    if (last?.lit === sum) last.until = now; else if (lit.length) window.dial.push({ lit: sum, from: now, until: now });
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
};
check('the dial takes its time for what is new, is quick for another pool, and does what a key says at once', { width: 1360 }, async (page) => {
  /** How long the dial ran until it showed `to`, in ms, and over how many numbers. */
  const ran = async (act, to) => {
    await act();
    await page.waitForFunction((to) => window.dial.length > 1 && window.dial.at(-1).lit === to && window.dial.at(-1).until - window.dial.at(-1).from > 100, to);
    return page.evaluate(() => {
      const all = window.dial;
      window.dial = all.slice(-1); // the next run begins there
      return { ms: Math.round(all.at(-1).from - all[0].until), numbers: all.length - 1 };
    });
  };
  const slowly = async (what, act, to) => { const { ms } = await ran(act, to); assert.ok(ms > 420 && ms < 1000, `${what}: ${ms} ms`); };
  const quickly = async (what, act, to) => { const { ms, numbers } = await ran(act, to); assert.ok(ms > 100 && ms < 400 && numbers > 4, `${what}: ${ms} ms, ${numbers} numbers`); };
  const atOnce = async (what, act, to) => { const { numbers } = await ran(act, to); assert.equal(numbers, 1, what); };
  const game = (name) => () => page.getByRole('button', { name }).click(), press = (key) => () => page.keyboard.press(key), choose = (name) => () => pool(page, name).click();

  await page.addInitScript(noteDial);
  await slowly('when the app opens', () => page.reload(), 61);
  await quickly('another pool', choose('Weapon'), 33);
  await atOnce('another pool, by a key', press('ArrowRight'), 45);
  await atOnce('another game, by a key', press('Control+2'), 78);
  await slowly('a game that was not open yet', game('Zenless Zone Zero'), 12);
  await quickly('a game that was', game('Genshin Impact'), 45);
  await quickly('back to the first pool', choose('Character'), 61);
  // Pulls that were added are news, also when somebody types while they arrive.
  await page.getByRole('button', { name: 'Refresh', exact: true }).click();
  await page.keyboard.press('Shift');
  await page.waitForFunction(() => document.querySelector('#pool-stage .count').innerText !== '61');
  const added = Number(await page.locator('#pool-stage .count').innerText());
  await slowly('pulls that were added', () => {}, added);
});

/** For the page time goes on by one sixtieth of a second with every frame, however long a busy PC takes for it. */
const frameClock = () => {
  const next = window.requestAnimationFrame.bind(window);
  let now = 0;
  const tick = () => { now += 1000 / 60; next(tick); };
  next(tick);
  performance.now = () => now;
  window.requestAnimationFrame = (run) => next(() => run(now));
};
check('the same count a second time is no news: the dial goes on as if nobody had answered', { width: 1360, mock: `(${frameClock})(); (${noteDial})(); (${() => {
  // The catalog was brought up to date when the app opened, and everything is read again. That answer comes when the dial is nearly there.
  let asked = 0;
  window.__wishtoryMock = {
    check_catalog: async (_, real) => ({ ...await real(), status: 'applied' }),
    get_pity: async ({ game }, real) => {
      if (game !== 'genshin') return real(); // the other games' figures are asked for ahead of their pages
      if (asked++) while (!(window.dial.at(-1)?.lit >= 55)) await new Promise((done) => { requestAnimationFrame(done); });
      window.__answers = asked;
      return real();
    }
  };
}})()` }, async (page) => {
  await page.waitForFunction(() => window.dial.at(-1)?.lit === 61 && window.dial.at(-1).until - window.dial.at(-1).from > 100);
  const { ms, answers } = await page.evaluate(() => ({ ms: Math.round(window.dial.at(-1).from - window.dial[0].until), answers: window.__answers }));
  assert.equal(answers, 2, 'the numbers were read again');
  assert.ok(ms < 660, `it took ${ms} ms`);
});

check('a key changes the pictures at once as well', { width: 1360 }, async (page) => {
  await settled(page);
  assert.deepEqual(await firstFrame(page, 'weapon', 'ArrowRight'), { moving: [], pictures: 2 });
});

/** Where something stands and how large it is, without what a transform does to it: "120,84,309,64". */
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
      const place = window.placeOf(tab), all = places.tabs[tab.innerText.split('\n').find((line) => /[a-z]/.test(line))] ??= [];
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
  for (const game of GAMES) check(`what comes late moves nothing of ${game} in ${width} by ${height}`, {
    width, height, query: '?slow=1', ...at(game), pictures: async () => { await sleep(300); return true; }, mock: NOTE_PLACES
  }, async (page) => {
    await ready(page);
    await settled(page);
    assert.deepEqual(await moved(page), []);
    const { outline, dial } = await page.evaluate(() => window.places);
    assert.equal(dial, outline, 'the dial stands where its outline stood');
  });

}
for (const [width, height] of [[1100, 760], [1366, 768], [1440, 900], [960, 1008], [800, 1000]]) {
  check(`the dial and the pulls saved stay where they are when the pool changes, in ${width} by ${height}`, { width, height, still: true, mock: NOTE_PLACES }, async (page) => {
    for (const game of ['Genshin Impact', 'Honkai: Star Rail', 'Zenless Zone Zero']) {
      await page.getByRole('button', { name: game }).click();
      await page.getByRole('tablist', { name: `Banners of ${game}` }).waitFor();
      await ready(page);
      const places = [];
      for (const tab of await strip(page).getByRole('tab').all()) {
        await tab.click();
        await becomes(() => tab.getAttribute('aria-selected'), 'true');
        places.push(await page.evaluate(() => ['.dial[role=img]', '.saved'].map((what) => window.placeOf(document.querySelector(`#pool-stage ${what}`))).map((place) => place.split(',').slice(0, 3).join()).join(' ')));
      }
      assert.equal(new Set(places).size, 1, `${game}: ${places.join(' | ')}`);
    }
  });
}

/** Notes everything that moves on the page: what of it, whether it comes or leaves, how long that takes, and whether it is quick at once. */
const NOTE_MOVES = () => {
  const moves = window.moves = new Set();
  const look = () => {
    for (const { effect } of document.getAnimations()) {
      if (!effect.target?.closest('#page')) continue;
      const keys = effect.getKeyframes(), { duration, easing } = effect.getTiming(), curve = easing === 'linear' ? keys[0].easing : easing;
      const what = Object.keys(keys[0]).filter((key) => !/offset|easing|composite/i.test(key)).join();
      // A change of something else, of `transform` for one, has no way.
      const way = 'opacity' in keys.at(-1) || 'opacity' in keys[0] ? (Number(keys.at(-1).opacity ?? 1) > Number(keys[0].opacity ?? 1) ? 'comes' : 'leaves') : 'moves';
      const half = keys.length > 2 ? Number(keys[Math.floor(keys.length / 2)].opacity) : null;
      const pace = half === null ? { 'cubic-bezier(0.16, 1, 0.3, 1)': 'quickly', linear: 'evenly' }[curve] ?? curve : Math.abs(half - 0.5) < 0.1 ? 'evenly' : 'quickly';
      moves.add(`${what} ${way} ${pace} in ${duration}`);
    }
    requestAnimationFrame(look);
  };
  look();
};
check('what moves on the page fades, comes quickly and leaves evenly, and no slower than a fifth of a second', {
  width: 1360, query: '?slow=1', prefs: { poolOf: { zenless: 'weapon' } }, pictures: async (url) => { await sleep(/AvatarImg|IconRole/.test(url) ? 700 : 100); return !/Mizuki/.test(url); }, init: NOTE_MOVES
}, async (page) => {
  await settled(page);
  for (const name of ['Weapon', 'Standard', 'Chronicled', 'Character']) { await pool(page, name).click(); await sleep(700); }
  await page.getByRole('button', { name: 'Zenless Zone Zero', exact: true }).first().click();
  await settled(page);
  const moves = [...await page.evaluate(() => [...window.moves])].sort();
  const fine = (move) => /^(opacity (comes quickly|leaves evenly)|visibility moves|transform moves quickly) /.test(move) && Number(move.split(' ').at(-1)) <= 200;
  assert.deepEqual(moves.filter((move) => !fine(move)), []);
  for (const move of ['opacity comes quickly in 200', 'opacity leaves evenly in 200', 'opacity comes quickly in 150']) assert.ok(moves.includes(move), `${move}: ${moves}`);
});

check('pictures that scripts move keep to the length and the curve of the styles', {
  width: 1360, prefs: { poolOf: { genshin: 'standard' } }, pictures: async (url) => { await sleep(/AvatarImg_[AD]/.test(url) ? 900 : 0); return true; }, mock: `(${NOTE_MOVES})(); (${() => {
    new MutationObserver((_, watching) => {
      watching.disconnect();
      document.documentElement.style.cssText = '--calm: 500ms; --ease-out: linear';
    }).observe(document, { childList: true });
  }})();`
}, async (page) => {
  await settled(page);
  await sleep(600); // the first one fades in as long
  // In the same place: the last one is there until nothing of it can be seen.
  const left = await page.evaluate(() => new Promise((done) => {
    const one = document.querySelector('#pool-stage .picture.visible');
    let last = 1;
    const look = () => { if (!one.isConnected) { done(last); return; } last = Number(getComputedStyle(one).opacity); requestAnimationFrame(look); };
    document.getElementById('pool-stage-tab-chronicled').click();
    look();
  }));
  assert.ok(left < 0.05, `it was taken away at ${left}`);
  // In other places, and with the letters between them.
  await pool(page, 'Weapon').click();
  await sleep(700);
  await pool(page, 'Character').click();
  await sleep(700);
  await settled(page);
  const moves = [...await page.evaluate(() => [...window.moves])].filter((move) => /^opacity/.test(move));
  assert.deepEqual(moves.filter((move) => / in (200|250)$|quickly/.test(move)), []);
  for (const way of ['comes', 'leaves']) assert.ok(moves.includes(`opacity ${way} evenly in 500`), `${way}: ${moves}`);
});

check('without animations everything is there at once', { width: 1360, still: true }, async (page) => {
  await becomes(() => seen(page), PEOPLE);
  assert.deepEqual(await firstFrame(page, 'weapon', 'click'), { moving: [], pictures: 2 });
  await becomes(() => seen(page), THINGS);
  await page.mouse.move(1300, 800);
  await sleep(300);
  assert.deepEqual([...new Set(await leaning(page))], ['0,0']);
});

// ---- Every window ----

/** Text of more than one line begins at one edge. Gives every block of it that does not; facts that only stand under each other,
    in a grid, are blocks of their own. */
const ragged = (page) => page.locator('#page').evaluate((all) => [...all.querySelectorAll('h2, h3, p, ol > li')]
  .flatMap((block) => (getComputedStyle(block).display === 'grid' && block.children.length ? [...block.children] : [block])).flatMap((block) => {
  if (!block.checkVisibility()) return [];
  const range = document.createRange(), lines = [], text = document.createTreeWalker(block, NodeFilter.SHOW_TEXT), rects = [];
  while (text.nextNode()) {
    if (!text.currentNode.data.trim() || text.currentNode.parentElement.closest('.visually-hidden')) continue;
    range.selectNodeContents(text.currentNode);
    rects.push(...range.getClientRects());
  }
  for (const { left, right, top, bottom } of rects) {
    if (right - left < 1) continue;
    const middle = (top + bottom) / 2, line = lines.find((one) => one.top < middle && middle < one.bottom);
    if (line) Object.assign(line, { left: Math.min(line.left, left), top: Math.min(line.top, top), bottom: Math.max(line.bottom, bottom) });
    else lines.push({ left, top, bottom });
  }
  const edges = lines.map((line) => line.left);
  return Math.max(...edges) - Math.min(...edges) > 2 ? [`"${block.textContent.trim().slice(0, 50)}" has lines that begin at ${edges.map(Math.round).join(' and ')}`] : [];
}));

/** From here up nothing on the page needs scrolling. */
const onScreen = ([width, height]) => width >= 960 && height >= 504;

const MINIMUM = { store: { 'wishtory.game': 'genshin' }, prefs: { accountOf: { genshin: '700246813' }, poolOf: { genshin: 'weapon' } } };
for (const [what, options] of [['genshin', at('genshin')], ['star_rail', at('star_rail')], ['zenless', at('zenless')], ['six pools', { ...at('zenless'), query: '?day=2026-09-01' }], ['a counter that is not known', MINIMUM]]) {
  check(`all pools show who is on or none does, and all do wherever each of them has the room, ${what}`, { ...options, height: 900 }, async (page) => {
    await settled(page);
    const wrong = [], some = { shown: 0, none: 0 };
    for (let width = 640; width <= 2560; width += width < 1600 ? 24 : 120) {
      await page.setViewportSize({ width, height: 900 });
      const { fit, shown } = await page.evaluate(async () => {
        for (let i = 0; i < 2; i++) await new Promise((done) => { requestAnimationFrame(done); });
        const pools = [...document.querySelectorAll('#page [role=tab] .pool')].filter((pool) => pool.querySelector('.faces')), box = (one) => one.getBoundingClientRect();
        return {
          fit: pools.map((pool) => box(pool.querySelector('.known')).width + parseFloat(getComputedStyle(pool).columnGap) + box(pool.querySelector('.faces')).width <= box(pool).width + 0.1),
          shown: pools.map((pool) => box(pool.querySelector('.faces')).top < box(pool).bottom && box(pool.querySelector('.faces')).height > 0)
        };
      });
      some[shown.includes(true) ? 'shown' : 'none']++;
      if (shown.some((one) => one !== fit.every(Boolean))) wrong.push(`${width}: room for ${fit.filter(Boolean).length} of ${fit.length}, shown by ${shown.filter(Boolean).length}`);
    }
    assert.deepEqual(wrong, []);
    assert.ok(some.shown && some.none, 'there are windows with the room and windows without it');
  });
}
/** Six pools in the evening between two banners, when nobody knows what comes next: the longest words there are, in every one of them. */
const LONGEST = () => {
  const open = (pool, more) => ({ ...pool, guaranteed: null, at_least: true, ...more });
  window.__wishtoryMock = {
    get_banners: async (_, real) => ({ ...await real(), banners: [] }),
    get_pity: async ({ game }, real) => {
      const all = (await real()).map((pool) => open(pool)); // both collaborations of Star Rail are among them
      return game === 'star_rail' ? [...all, open(all[1], { pool: 'beginner', label: 'Departure Warp' })] : all;
    }
  };
};
for (const [what, options, words, most] of [
  ['zenless as it is', { ...at('zenless'), query: '?day=2026-09-01' }, ['50/50', '7 d left'], 1],
  ['zenless with the longest words', { ...at('zenless'), query: '?day=2026-09-01', mock: LONGEST }, ['Not known yet', 'No banner now'], 1],
  ['zenless with one less', { ...at('zenless'), query: '?day=2026-09-01', mock: () => { window.__wishtoryMock = { get_pity: async (_, real) => (await real()).slice(0, 5) }; } }, ['50/50', '7 d left'], 1],
  ['star_rail with the longest words', { ...at('star_rail'), mock: LONGEST }, ['Not known yet'], 2]
]) {
  check(`many pools never push the stage out of the window, and none is told of in part, ${what}`, options, async (page) => {
    const count = what.endsWith('one less') ? 5 : 6;
    await becomes(() => page.locator('#page [role=tab]').count(), count);
    for (const word of words) await strip(page).getByText(word).first().waitFor();
    const wrong = [];
    for (const height of [504, 800]) for (let width = 960; width <= 1700; width += width < 1300 ? 8 : 40) {
      await page.setViewportSize({ width, height });
      const { rows, over, parts, lost, told } = await page.evaluate(async () => {
        for (let i = 0; i < 2; i++) await new Promise((done) => { requestAnimationFrame(done); });
        const box = (one) => one.getBoundingClientRect(), tabs = [...document.querySelectorAll('#page [role=tab]')], main = document.getElementById('page');
        const shown = [...document.querySelectorAll('#page [role=tab] :is(b, .facts > *)')].filter((one) => box(one).height && box(one).top < box(one.closest('.words')).bottom - 1);
        return {
          rows: new Set(tabs.map((tab) => Math.round(box(tab).top))).size, over: main.scrollHeight - main.clientHeight,
          parts: shown.filter((one) => box(one).right > box(one.closest('.pool')).right + 1 || box(one).bottom > box(one.closest('.words')).bottom + 1).map((one) => one.textContent),
          // A word goes only where there is no room for it after those before it.
          lost: [...document.querySelectorAll('#page [role=tab] .facts')].flatMap((facts) => {
            const room = box(facts.closest('.pool')).right - box(facts).left, gap = parseFloat(getComputedStyle(facts).columnGap);
            let taken = -gap;
            return [...facts.children].filter((one) => { taken += gap + box(one).width; return box(one).height && taken <= room && !shown.includes(one); }).map((one) => one.textContent);
          }),
          told: shown.filter((one) => one.matches('b')).length
        };
      });
      // A low window has no line to spare. In a higher one a second row says more than words that are left out.
      if (rows > (height < 600 || width >= 1040 ? 1 : most) || over > 0 || parts.length || lost.length || told < count) wrong.push(`${width}x${height}: ${rows} rows, ${over} px over, ${told} names, in part: ${parts.join(', ') || 'none'}, room for: ${lost.join(', ') || 'none'}`);
    }
    assert.deepEqual(wrong, []);
  });
}
check('no frame shows who is on in some pools only, from the first one on', { ...MINIMUM, width: 1280, height: 720, init: () => {
  // It tells what was painted. A look in an animation frame comes before the page has heard of the sizes in that frame.
  const shown = window.__shown = new Map();
  window.__some = [];
  const painted = new IntersectionObserver((all) => {
    for (const { target, intersectionRatio } of all) shown.set(target, intersectionRatio > 0.5); // what only touches the edge counts as seen otherwise
    for (const one of shown.keys()) if (!one.isConnected) shown.delete(one);
    window.__some.push(new Set(shown.values()).size > 1);
  }, { threshold: 0.5 });
  new MutationObserver(() => { for (const one of document.querySelectorAll('#page [role=tab] .faces')) if (!shown.has(one)) { shown.set(one, null); painted.observe(one); } })
    .observe(document, { childList: true, subtree: true });
} }, async (page) => {
  await settled(page);
  const now = () => page.evaluate(() => [...window.__shown.values()]);
  assert.deepEqual(await now(), [false, false]);
  await page.setViewportSize({ width: 1600, height: 720 });
  await becomes(now, [true, true]);
  await page.setViewportSize({ width: 1280, height: 720 });
  await becomes(now, [false, false]);
  for (const key of ['Control+2', 'Control+1']) { await page.keyboard.press(key); await sleep(300); await settled(page); }
  const seen = await page.evaluate(() => window.__some);
  assert.ok(seen.length > 4, `${seen.length} times`);
  assert.equal(seen.filter(Boolean).length, 0, `of ${seen.length} times`);
});

/** What is no overflow but not right either: art without room to be seen, or with nothing but sky over it, words on it, a name
 * wider than the place of its figure, a dial that is small beside its words or has them in its ticks, and tabs in two rows on a screen. */
const cramped = (page, size) => page.evaluate((screen) => {
  const rem = parseFloat(getComputedStyle(document.documentElement).fontSize), wrong = [];
  /** A frame that is as wide as its place cannot be higher, nor can what hangs in a square place, as a W-Engine does; everything else can. */
  const filled = (art) => {
    if (art.closest('.figures.square') && art.clientHeight >= art.clientWidth - 1) return true;
    const img = art.querySelector('.visible img[src*="LightConeMaxFigures"]');
    return img !== null && img.clientHeight * (img.style.getPropertyValue('--box-ratio') || 1) > art.clientWidth - 2;
  };
  const least = Math.min(...[...document.querySelectorAll('#pool-stage .art')].filter((art) => !filled(art)).map((art) => art.getBoundingClientRect().height / rem));
  if (least < 12) wrong.push(`the art is only ${least.toFixed(1)} rem high`);
  /** How much of the place of somebody is empty above what one sees. Of the file of a weapon most is empty, and a figure keeps its proportions. */
  const sky = (art) => {
    const img = art.querySelector('.visible img'), shape = img?.parentElement.classList, high = art.clientHeight;
    if (shape?.contains('thing')) return 1 - (img.clientHeight * (img.style.getPropertyValue('--box-high') || 1)) / high;
    if (shape?.contains('figure')) return 1 - Math.min(img.clientHeight, (img.clientWidth * img.naturalHeight) / img.naturalWidth) / high;
    const it = art.querySelector('.painting.visible, .printed.visible canvas, .emblem');
    return it ? (it.getBoundingClientRect().top - art.getBoundingClientRect().top) / high : 1;
  };
  for (const figures of document.querySelectorAll('#page .figures')) {
    const empty = Math.min(...[...figures.querySelectorAll('.art')].map(sky));
    // Letters that stand in for pictures are in the middle of the height a figure would have there.
    if (empty > (figures.querySelector('.picture.visible') ? 0.45 : 0.5)) wrong.push(`over "${figures.querySelector('.who')?.textContent}" ${empty.toFixed(2)} of the stage is empty`);
    // What is framed hangs in the middle, with all that belongs to it.
    if (figures.querySelector('.visible img[src*="LightConeMaxFigures"]') && !figures.querySelector('.visible img:not([src*="LightConeMaxFigures"])')) {
      const box = figures.getBoundingClientRect(), [first] = figures.querySelectorAll('.face'), what = `"${first.querySelector('.who').textContent}"`;
      const place = first.querySelector('.place').getBoundingClientRect(), end = Math.max(...[...figures.children].map((one) => one.getBoundingClientRect().bottom));
      const over = place.top - box.top, under = box.bottom - end;
      if (Math.abs(over - under) > 2 || empty > 0.15) wrong.push(`${what} hangs ${over.toFixed()} px under the top and ${under.toFixed()} px over the bottom, with ${empty.toFixed(2)} of its place empty`);
      // The first line of the names, which can have one or two, stands right under the frames.
      const far = Math.min(...[...figures.querySelectorAll('.who')].map((name) => name.getBoundingClientRect().top)) - place.bottom;
      if (far > rem) wrong.push(`the names stand ${far.toFixed()} px under ${what}`);
    }
  }
  for (const face of document.querySelectorAll('#page .face')) {
    const place = face.querySelector('.place').getBoundingClientRect(), name = face.querySelector('.who'), words = document.createRange();
    if (!name) continue;
    words.selectNodeContents(name);
    const wide = words.getBoundingClientRect().width;
    if (wide > place.width) wrong.push(`"${name.textContent}" is ${(wide / place.width).toFixed(2)} times as wide as the place of its figure`);
  }
  // Words never stand on the art, not even while it leans.
  const LEAN = 6, art = [...document.querySelectorAll('#page .picture.visible')].map((one) => one.getBoundingClientRect());
  for (const block of document.querySelectorAll('#page .stage :is(.words, .begin) :is(h2, p, li, button)')) {
    if (!block.checkVisibility()) continue;
    const box = block.getBoundingClientRect();
    const over = Math.max(...art.map((one) => Math.min(one.right + LEAN - box.left, box.right - one.left + LEAN, one.bottom + LEAN - box.top, box.bottom - one.top + LEAN)));
    if (over > 0.5) wrong.push(`"${block.innerText.slice(0, 30)}" stands ${over.toFixed(1)} px on the art`);
  }
  const main = document.querySelector('#pool-stage .dial[role=img]')?.getBoundingClientRect().width / rem;
  if (screen && main < 9) wrong.push(`the dial is only ${main.toFixed(1)} rem wide`);
  for (const dial of document.querySelectorAll('#page .dial[role=img]')) {
    const { left, top, width, height } = dial.getBoundingClientRect(), x = left + width / 2, y = top + height / 2;
    const corners = [...dial.querySelectorAll('path')].flatMap((path) => [...path.getAttribute('d').matchAll(/[ML](\S+) (-?[\d.]+)/g)]);
    const from = Math.min(...corners.map(([, right, down]) => Math.hypot(right, down) * width / 200));
    for (const word of dial.querySelectorAll('.middle > *')) {
      const box = word.getBoundingClientRect(), far = Math.max(...[box.left, box.right].map((side) => Math.hypot(side - x, (box.top + box.bottom) / 2 - y)));
      if (far > from - 1) wrong.push(`"${word.innerText}" reaches ${(far - from).toFixed(1)} px into the ticks of its dial`);
    }
  }
  // Which pools show who is on says nothing about them: all that have somebody do, or none.
  const faces = [...document.querySelectorAll('#page [role=tab] .pool')].filter((pool) => pool.querySelector('.faces'));
  const shown = faces.filter((pool) => { const one = pool.querySelector('.faces').getBoundingClientRect(); return one.height > 0 && one.top < pool.getBoundingClientRect().bottom; });
  if (shown.length && shown.length < faces.length) wrong.push(`${shown.length} of ${faces.length} pools show who is on`);
  const rows = new Set([...document.querySelectorAll('#page [role=tab]')].map((tab) => Math.round(tab.getBoundingClientRect().top))).size;
  if (screen && rows > 1) wrong.push(`the strip has ${rows} rows`);
  return wrong;
}, onScreen(size));

/** Everybody on the page has come and nobody of the last pool is left: each place has one picture, or the emblem alone. Then two frames for what was measured. */
async function settled(page) {
  await becomes(() => page.locator('#page .art').evaluateAll((all) => all.length > 0 && all.every((art) => {
    if (art.matches('[data-leaves]')) return false;
    const pictures = art.querySelectorAll('.picture');
    return pictures.length ? pictures.length === 1 && pictures[0].matches('.visible') : art.querySelector('.emblem') !== null;
  })), true);
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(done)))));
}

/** Everything that is wrong with the page in a window of this size. */
async function faults(page, size, oneScreen = onScreen(size)) {
  await settled(page);
  return [...await misfits(page, { oneScreen }), ...await ragged(page), ...await cramped(page, size)];
}

/** Also turned screens of 1440p and 4K, and small or low windows that were zoomed in. */
const WINDOWS = [...SIZES, [1024, 768], [1440, 2560], [2160, 3840], [853, 360], [490, 800], [320, 240]];

for (const game of GAMES) {
  later(`every pool of ${game} fits every window`, 3, async () => {
    const wrong = [];
    wrong.push(...await atEverySize(app.url, { ...at(game), sizes: WINDOWS, act: async (page, size) => {
      const tabs = strip(page).getByRole('tab');
      for (let i = 0; i < await tabs.count(); i++) {
        await tabs.nth(i).click();
        await becomes(() => tabs.nth(i).getAttribute('aria-selected'), 'true');
        await settled(page);
        // The smallest window shows two people, their dial and what it says without scrolling, unless the strip takes a second row there.
        const whole = onScreen(size) || (size[0] === 640 && await tabs.count() < 5 && await stage(page).locator('.face').count() < 3);
        wrong.push(...(await faults(page, size, whole)).map((line) => `${size.join('x')}, pool ${i + 1}: ${line}`));
      }
    } }));
    assert.deepEqual(wrong, []);
  });
}

check('where a crowd leaves no room for both, how far one is comes before who is on', { ...at('star_rail'), width: 640, height: 480 }, async (page) => {
  await settled(page);
  const { dial, field, faces, window } = await stage(page).evaluate((all) => {
    const edges = (what) => { const { top, bottom } = all.querySelector(what).getBoundingClientRect(); return { top, bottom }; };
    return { dial: edges('.dial[role=img]'), field: edges('[role=spinbutton]'), faces: edges('.figures'), window: innerHeight };
  });
  assert.equal(await stage(page).locator('.face').count(), 4);
  assert.ok(Math.max(dial.bottom, field.bottom) <= window, `the dial ends at ${dial.bottom} and the pulls saved at ${field.bottom} of ${window}`);
  assert.ok(faces.top >= Math.max(dial.bottom, field.bottom), `they stand at ${faces.top}`);
});

const UNSURE = () => { window.__wishtoryMock = { get_pity: async (_, real) => (await real()).map((pool) => ({ ...pool, guaranteed: null, at_least: true })) }; };
/** Asked about with the widest dates there are, since the last 5★. */
const ASKED = () => { window.__wishtoryMock = { get_pity: async (_, real) => (await real()).map((pool) => ({
  ...pool, recent_fives: pool.recent_fives.map((five) => ({ ...five, time: '2025-01-01 12:00:00' })),
  gaps: pool.gaps.map((gap) => ({ ...gap, from: '2025-05-20 12:00:00', to: '2026-05-20 12:00:00' }))
})) }; };
const STATES = [
  ['somebody without an account', { ...at('genshin'), query: '?accounts=0' }], ['somebody without an account and four on the stage', { ...at('star_rail'), query: '?accounts=0' }],
  ['six pools at once', { ...at('zenless'), query: '?day=2026-09-01' }],
  ['a counter that is only a minimum', { store: { 'wishtory.game': 'genshin' }, prefs: { accountOf: { genshin: '700246813' }, poolOf: { genshin: 'weapon' }, pullsToSpend: { 'genshin|700246813': 9999 } } }],
  ['a guarantee that is not known', { ...at('genshin'), mock: UNSURE }],
  ['a question that only the person can answer', { ...at('star_rail'), prefs: { accountOf: { star_rail: '600135792' }, pullsToSpend: { 'star_rail|600135792': 9999 } }, mock: ASKED }],
  ['pulls that are missing', { ...at('zenless'), prefs: { accountOf: { zenless: '1500864209' }, pullsToSpend: { 'zenless|1500864209': 9999 } } }],
  ['pictures that are not there', at('star_rail', { pictures: false })]
];
for (const [name, { mock, ...options }] of STATES) {
  later(`${name}: fits every window`, 3, async () => {
    const wrong = [];
    wrong.push(...await atEverySize(app.url, { sizes: WINDOWS, init: mock, ...options, act: async (page, size) => {
      wrong.push(...(await faults(page, size)).map((line) => `${size.join('x')}: ${line}`));
    } }));
    assert.deepEqual([...new Set(wrong)], []);
  });
}

check('a wide window shows the next pool beside the chosen one, an upright one under it, and a common one none', { width: 2560, height: 1080, ...at('zenless'), mock: () => {
  // Notes how wide the chosen stage is in every frame that is really painted: the task after a frame begins when that is done.
  const seen = window.__wide = new Set(), { port1, port2 } = new MessageChannel();
  port1.onmessage = () => {
    if (document.querySelector('#pool-stage h2')) seen.add(Math.round(document.querySelector('#pool-stage').getBoundingClientRect().width));
    requestAnimationFrame(() => port2.postMessage(0));
  };
  port2.postMessage(0);
} }, async (page) => {
  const boxes = async () => Promise.all([page.locator('#pool-stage'), page.getByRole('region', { name: 'W-Engine Channel' })].map((one) => one.boundingBox({ timeout: 2000 })));
  await becomes(async () => { const [chosen, next] = await boxes(); return next.x >= chosen.x + chosen.width && Math.abs(next.y - chosen.y) < 2; }, true);
  assert.equal(await page.evaluate(() => window.__wide.size), 1, 'it has had its width from the first frame on');
  await page.setViewportSize({ width: 1080, height: 1920 });
  await becomes(async () => { const [above, under] = await boxes(); return under.y >= above.y + above.height && Math.abs(under.x - above.x) < 2; }, true);
  await page.setViewportSize({ width: 1920, height: 1080 });
  await becomes(() => page.locator('#page section').count(), 0);
});

check('a pool and the stage beside give way under the button of the mouse, and nothing of the click is lost for it', { width: 2560, height: 1080, ...at('zenless') }, async (page) => {
  const beside = page.getByRole('region', { name: 'W-Engine Channel' }), chosen = page.locator('#page [role=tab][aria-selected=true] b');
  const tab = page.getByRole('tab', { name: /W-Engine/ }), box = await beside.boundingBox();
  // In a corner of the stage, far from the name that is the button: all of it can be pressed.
  const corner = [box.x + box.width - 3, box.y + box.height - 3], middle = async () => { const b = await tab.boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
  for (const [name, what, place] of [['stage', beside.locator('h2 span'), corner], ['pool', tab.locator('.pool'), await middle()]]) {
    await page.getByRole('tab', { name: /Exclusive/ }).click();
    const wide = async () => (await what.boundingBox()).width, before = await wide();
    await page.mouse.move(...place);
    await page.mouse.down();
    await becomes(async () => { const share = await wide() / before; return share > 0.95 && share < 0.98 ? `the ${name} gives way` : `the ${name} is at ${share.toFixed(3)}`; }, `the ${name} gives way`);
    await page.mouse.up();
    await becomes(() => chosen.textContent(), 'W-Engine');
  }
});

check('a window that is dragged fits at every step', { width: 640, height: 480 }, async (page) => {
  const steps = [[640, 480], [820, 560], [960, 504], [1100, 700], [1280, 720], [1500, 800], [1920, 1080], [2560, 1080], [1700, 1300], [1200, 1300], [1080, 1920], [960, 1500], [960, 1008]];
  for (const [width, height] of steps) {
    await page.setViewportSize({ width, height });
    assert.deepEqual(await faults(page, [width, height]), []);
  }
});

await finish();
