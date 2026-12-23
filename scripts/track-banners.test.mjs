import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { buildReport, draftZenlessRows, insertRows, newFiveStarItems, newFiveStars, nextZenlessWindows, parsePaimonCharacters, parsePaimonWeapons, scheduleNotes, toWindow, trackAll, trackBanners } from './track-banners.mjs';

const text = `export const banners = {
  characters: [
    {
      name: "Void Star's Advent",
      shortName: 'Skirk',
      start: '2026-09-23 06:00:00',
      end: '2026-10-13 17:59:59',
      featured: ['skirk', 'escoffier'],
      featuredRare: ['x'],
      version: '7.1',
    },
    // {
    //   name: 'Commented out',
    // },
    {
      name: 'Second Phase',
      start: '2026-10-13 18:00:00',
      end: '2026-11-03 14:59:00',
      featured: ['venti'],
      version: '7.1',
    },
  ],
  weapons: [
    { name: 'Not a character', start: '2026-01-01 00:00:00', end: '2026-01-02 00:00:00', featured: ['x'] },
  ],
};`;

test('reads the character list without running the file', () => {
  const rows = parsePaimonCharacters(text);
  assert.equal(rows.length, 2);
  assert.deepEqual(rows[0], { name: "Void Star's Advent", start: '2026-09-23 06:00:00', end: '2026-10-13 17:59:59', version: '7.1', featured: ['skirk', 'escoffier'] });
  assert.deepEqual(rows[1].featured, ['venti']);
  assert.throws(() => parsePaimonCharacters('export const banners = {}'));
});

test('turns Paimon.moe times into the list conventions', () => {
  const [first, second] = parsePaimonCharacters(text);
  assert.deepEqual(toWindow(first), { start: '2026-09-22 15:00:00', end: '2026-10-13 17:59:59' });
  assert.deepEqual(toWindow(second), { start: '2026-10-13 18:00:00', end: '2026-11-03 14:59:59' });
  assert.equal(toWindow({ start: '2026-10-13 09:00:00', end: '2026-10-14 17:59:59' }), null);
});

test('ends a 17:59:59 phase at 14:59:59 when the next update opens the following day', () => {
  const lastPhase = { name: 'Last', start: '2026-10-13 18:00:00', end: '2026-11-03 17:59:59', featured: ['x'] };
  const launches = new Set(['2026-11-04']);
  assert.equal(toWindow(lastPhase, launches).end, '2026-11-03 14:59:59');
  // Without a launch the next day, or at 14:59, nothing changes.
  assert.equal(toWindow(lastPhase, new Set(['2026-11-10'])).end, '2026-11-03 17:59:59');
  assert.equal(toWindow(lastPhase).end, '2026-11-03 17:59:59');
  assert.equal(toWindow({ ...lastPhase, end: '2026-11-03 14:59:00' }, launches).end, '2026-11-03 14:59:59');
  // Paimon.moe's 17:59:00 typo is normalised first, then follows the same rule.
  assert.equal(toWindow({ ...lastPhase, end: '2026-11-03 17:59:00' }, launches).end, '2026-11-03 14:59:59');
});

test('does not report the convention as a difference from Paimon.moe', () => {
  const upstream = [
    { name: 'Phase II', start: '2026-10-13 18:00:00', end: '2026-11-03 17:59:59', version: '7.1', featured: ['venti'] },
    { name: 'Next update', start: '2026-11-04 06:00:00', end: '2026-11-24 17:59:59', version: '7.2', featured: ['skirk'] },
  ];
  const mine = [
    { id: 'hk4e-character-2026-10-13', game: 'hk4e', pool: 'character', name: 'Phase II', start: '2026-10-13 18:00:00', end: '2026-11-03 14:59:59', featured_5: ['3'] },
    { id: 'hk4e-character-2026-11-04', game: 'hk4e', pool: 'character', name: 'Next', start: '2026-11-03 15:00:00', end: '2026-11-24 17:59:59', featured_5: ['1'] },
  ];
  assert.deepEqual(trackBanners(upstream, mine, items).problems, []);
});

const items = [
  { game: 'hk4e', id: '1', kind: 'character', rarity: 5, name: 'Skirk', paimon_key: 'skirk' },
  { game: 'hk4e', id: '2', kind: 'character', rarity: 5, name: 'Escoffier', paimon_key: 'escoffier' },
  { game: 'hk4e', id: '3', kind: 'character', rarity: 5, name: 'Venti', paimon_key: 'venti' },
];
const ours = [{ id: 'hk4e-character-2026-09-23', game: 'hk4e', pool: 'character', name: "Void Star's Advent / La Chanson Cerise", start: '2026-09-22 15:00:00', end: '2026-10-13 17:59:59', featured_5: ['1', '2'] }];

test('drafts only events newer than the list and leaves matching ones alone', () => {
  const { added, problems } = trackBanners(parsePaimonCharacters(text), ours, items);
  assert.deepEqual(problems, []);
  assert.deepEqual(added, [{ id: 'hk4e-character-2026-10-13', game: 'hk4e', pool: 'character', name: 'Second Phase', start: '2026-10-13 18:00:00', end: '2026-11-03 14:59:59', featured_5: ['3'] }]);
});

test('reports a difference or an unknown character instead of editing', () => {
  const wrongEnd = [{ ...ours[0], end: '2026-10-13 17:59:00' }];
  assert.match(trackBanners(parsePaimonCharacters(text), wrongEnd, items).problems[0], /differs from Paimon\.moe \(end/);
  const noItems = items.filter((i) => i.id !== '2');
  assert.match(trackBanners(parsePaimonCharacters(text), ours, noItems).problems[0], /no entry for escoffier/);
});

test('inserts drafted rows after the last Genshin character row', () => {
  const file = '{\n  "banners": [\n    {"id": "hk4e-character-a", "game": "hk4e"},\n    {"id": "hk4e-weapon-a", "game": "hk4e"}\n  ]\n}';
  const out = insertRows(file, [{ id: 'hk4e-character-b', game: 'hk4e', pool: 'character', name: 'N', start: 's', end: 'e', featured_5: ['1'] }]);
  const lines = out.split('\n');
  assert.match(lines[3], /"id": "hk4e-character-b".*"featured_5": \["1"\]\},$/);
  assert.match(lines[4], /hk4e-weapon-a/);
});

// ---- Weapon events ----------------------------------------------------------------------------------------
const weaponText = `export const banners = {
  characters: [
    { name: 'A character', start: '2026-10-13 18:00:00', end: '2026-11-03 14:59:59', featured: ['venti'], version: '7.1' },
  ],
  weapons: [
    {
      name: 'Epitome Invocation',
      start: '2026-10-13 18:00:00',
      end: '2026-11-03 14:59:59',
      featured: ['staff_of_homa', 'skyward_harp'],
      featuredRare: ['the_flute'],
      version: '7.1',
    },
    {
      name: 'Epitome Invocation',
      start: '2026-11-04 06:00:00',
      end: '2026-11-24 17:59:59',
      featured: ['amos_bow', 'skyward_harp'],
      version: '7.2',
    },
  ],
  chronicled: [
    { name: 'Chronicled Wish', start: '2026-01-01 00:00:00', end: '2026-02-01 00:00:00', featured: ['venti'] },
  ],
};`;
const weaponItems = [
  ...items,
  { game: 'hk4e', id: '101', kind: 'weapon', rarity: 5, name: 'Staff of Homa', paimon_key: 'staff_of_homa' },
  { game: 'hk4e', id: '102', kind: 'weapon', rarity: 5, name: 'Skyward Harp', paimon_key: 'skyward_harp' },
  { game: 'hk4e', id: '103', kind: 'weapon', rarity: 5, name: "Amos' Bow", paimon_key: 'amos_bow' },
];
const oursWeapon = [
  { id: 'hk4e-weapon-2026-10-13', game: 'hk4e', pool: 'weapon', name: 'Epitome Invocation', start: '2026-10-13 18:00:00', end: '2026-11-03 14:59:59', featured_5: ['102', '101'] },
];

test('reads the weapon list, and only the weapon list', () => {
  const rows = parsePaimonWeapons(weaponText);
  assert.equal(rows.length, 2);
  assert.deepEqual(rows[0].featured, ['staff_of_homa', 'skyward_harp']);
  assert.equal(parsePaimonCharacters(weaponText).length, 1);
  assert.throws(() => parsePaimonWeapons('export const banners = { characters: [\n  ],\n}'), /no weapons list/);
});

test('drafts a weapon event newer than the list, leaves a matching one alone, and never mixes in a character', () => {
  const { added, problems } = trackBanners(parsePaimonWeapons(weaponText), oursWeapon, weaponItems, 'weapon');
  assert.deepEqual(problems, []);
  assert.deepEqual(added, [{ id: 'hk4e-weapon-2026-11-04', game: 'hk4e', pool: 'weapon', name: 'Epitome Invocation', start: '2026-11-03 15:00:00', end: '2026-11-24 17:59:59', featured_5: ['103', '102'] }]);
  // A character event named by a weapon key is an unknown item for the weapon check, not a silent match.
  const noWeapon = weaponItems.filter((i) => i.id !== '103');
  assert.match(trackBanners(parsePaimonWeapons(weaponText), oursWeapon, noWeapon, 'weapon').problems[0], /no entry for amos_bow/);
  // The default pool is still the character list.
  assert.equal(trackBanners(parsePaimonCharacters(text), ours, items).added.length, 1);
});

test('reports a weapon event that differs instead of editing it', () => {
  const wrong = [{ ...oursWeapon[0], featured_5: ['101', '103'], end: '2026-11-03 17:59:59' }];
  const problem = trackBanners(parsePaimonWeapons(weaponText), wrong, weaponItems, 'weapon').problems[0];
  assert.match(problem, /differs from Paimon\.moe \(featured 101\/103 against 101\/102; end/);
});

test('inserts each drafted row after the last row of its own pool', () => {
  const file = '{\n  "banners": [\n    {"id": "hk4e-character-a", "game": "hk4e"},\n    {"id": "hk4e-character-b", "game": "hk4e"},\n    {"id": "hk4e-weapon-a", "game": "hk4e"},\n    {"id": "nap-character-a", "game": "nap"}\n  ]\n}';
  const row = (pool) => ({ id: `hk4e-${pool}-new`, game: 'hk4e', pool, name: 'N', start: 's', end: 'e', featured_5: ['1'] });
  const lines = insertRows(file, [row('weapon'), row('character')]).split('\n');
  const ids = lines.map((l) => /"id": "([^"]+)"/.exec(l)?.[1]).filter(Boolean);
  assert.deepEqual(ids, ['hk4e-character-a', 'hk4e-character-b', 'hk4e-character-new', 'hk4e-weapon-a', 'hk4e-weapon-new', 'nap-character-a']);
  assert.throws(() => insertRows('{\n  "banners": [\n    {"id": "hk4e-character-a"}\n  ]\n}', [row('weapon')]), /No Genshin weapon rows/);
});

test('the report names a drafted weapon event and asks for the second title only for characters', () => {
  const weapon = { id: 'w', game: 'hk4e', pool: 'weapon', name: 'Epitome Invocation', start: 's', end: 'e', featured_5: ['1'] };
  const character = { ...weapon, id: 'c', pool: 'character', name: 'Banner' };
  const onlyWeapon = buildReport({ added: [weapon], problems: [], newFives: [] });
  assert.match(onlyWeapon, /- Weapon: Epitome Invocation: s to e/);
  assert.doesNotMatch(onlyWeapon, /second banner/);
  assert.match(buildReport({ added: [character], problems: [], newFives: [] }), /second banner/);
});

test('lists only 5-star characters that are new', () => {
  const previous = [items[0]];
  assert.deepEqual(newFiveStars(previous, items), ['Escoffier (hk4e)', 'Venti (hk4e)']);
  assert.equal(buildReport({ added: [], problems: [], newFives: [] }), '');
  assert.match(buildReport({ added: [], problems: ['x'], newFives: ['Venti (hk4e)'] }), /Needs a look[\s\S]*New 5-star characters/);
});

// ---- Games without a public schedule ----------------------------------------------------------------------
const realBanners = JSON.parse(readFileSync(new URL('../catalog/banners.json', import.meta.url), 'utf8')).banners;
const zenless = (end, extra = {}) => ({ id: 'nap-character-x', game: 'nap', pool: 'character', name: 'N', start: '2026-01-01 12:00:00', end, featured_5: ['1'], ...extra });

test('the next Zenless windows open the second the last one ends, and alternate 20 and 22 days', () => {
  assert.deepEqual(nextZenlessWindows([zenless('2026-12-01 14:59:59')]), [
    { start: '2026-12-01 15:00:00', end: '2026-12-23 11:59:59' },
    { start: '2026-12-23 12:00:00', end: '2027-01-12 14:59:59' },
  ]);
  assert.equal(nextZenlessWindows([zenless('2026-12-01 14:59:59')], 1).length, 1);
});

test('says nothing when the last end is not a time the rule knows, or there is no list', () => {
  assert.deepEqual(nextZenlessWindows([zenless('2026-12-01 10:00:00')]), []);
  assert.deepEqual(nextZenlessWindows([]), []);
  // The second window is only worked out when the first one is.
  assert.equal(nextZenlessWindows([zenless('2026-12-01 14:59:59')], 5).length, 5);
});

test('the rule reproduces every Zenless window of 2026-04 to 2026-11 in the real list', () => {
  // A fixed slice of history, so a future window that breaks the pattern cannot fail this on valid data.
  const windows = [...new Map(realBanners.filter((b) => b.game === 'nap' && b.pool === 'character').map((b) => [b.start, b])).values()]
    .filter((b) => b.start >= '2026-04-15' && b.start <= '2026-11-11 23:59:59')
    .sort((a, b) => a.start.localeCompare(b.start));
  assert.ok(windows.length >= 8, `only ${windows.length} windows in the slice`);
  for (let i = 1; i < windows.length; i++) {
    const before = realBanners.filter((b) => b.game === 'nap' && b.end < windows[i].start);
    const [predicted] = nextZenlessWindows(before, 1);
    assert.deepEqual(predicted, { start: windows[i].start, end: windows[i].end }, `window ${windows[i].start}`);
  }
});

const agent = (id, name) => ({ game: 'nap', id, name, kind: 'character', rarity: 5 });
const listEndingDec1 = [zenless('2026-12-01 14:59:59')];
const now = '2026-11-29 08:00:00';

test('drafts a row per new agent in each of the next two windows, with ids that follow the list', () => {
  const { windows, rows } = draftZenlessRows(listEndingDec1, [agent('1701', 'Alpha')], now);
  assert.equal(windows.length, 2);
  assert.deepEqual(rows[0][0], { id: 'nap-character-2026-12-02', game: 'nap', pool: 'character', name: 'Alpha (banner title to add)', start: '2026-12-01 15:00:00', end: '2026-12-23 11:59:59', featured_5: ['1701'] });
  assert.equal(rows[1][0].id, 'nap-character-2026-12-23'); // a 12:00:00 start keeps its own date
  const two = draftZenlessRows(listEndingDec1, [agent('1701', 'Alpha'), agent('1702', "Bea O'Neil")], now);
  assert.deepEqual(two.rows[0].map((r) => r.id), ['nap-character-2026-12-02-alpha', 'nap-character-2026-12-02-bea-o-neil']);
  assert.equal(draftZenlessRows(listEndingDec1, [agent('1703', '光')], now).rows[0][0].id, 'nap-character-2026-12-02'); // one agent: no suffix
  assert.equal(draftZenlessRows(listEndingDec1, [agent('1703', '光'), agent('1704', '影')], now).rows[0][0].id, 'nap-character-2026-12-02-1703'); // no latin letters: the id
});

test('the id rule used for drafts matches every Zenless row already in the list', () => {
  for (const b of realBanners.filter((x) => x.game === 'nap' && /^nap-(character|weapon)-\d{4}-\d{2}-\d{2}/.test(x.id))) {
    const date = /(\d{4}-\d{2}-\d{2})/.exec(b.id)[1];
    const day = new Date(`${b.start.slice(0, 10)}T00:00:00Z`);
    if (b.start.endsWith('15:00:00')) day.setUTCDate(day.getUTCDate() + 1);
    assert.equal(date, day.toISOString().slice(0, 10), b.id);
  }
});

test('skips agents a banner already features, and a list whose last window has ended', () => {
  const featured = [...listEndingDec1, zenless('2026-12-01 14:59:59', { id: 'nap-character-y', featured_5: ['1701'] })];
  assert.deepEqual(draftZenlessRows(featured, [agent('1701', 'Alpha')], now).rows, []);
  // Still drafted while the predicted window is running (the list is only a few days behind), not once it has ended.
  assert.equal(draftZenlessRows(listEndingDec1, [agent('1701', 'Alpha')], '2026-12-05 00:00:00').rows.length, 2);
  assert.deepEqual(draftZenlessRows(listEndingDec1, [agent('1701', 'Alpha')], '2027-01-01 00:00:00').rows, []);
  assert.deepEqual(draftZenlessRows(listEndingDec1, [], now).rows, []);
});

test('every drafted row would pass the checks the app makes on its banner list', () => {
  const taken = new Set(realBanners.map((b) => b.id));
  const { rows } = draftZenlessRows(realBanners, [agent('1701', 'Alpha'), agent('1702', 'Bea')], '2026-11-29 08:00:00');
  assert.ok(rows.flat().length >= 4);
  const clock = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/;
  for (const r of rows.flat()) {
    assert.ok(['character', 'weapon'].includes(r.pool) && r.game === 'nap');
    assert.ok(r.id.trim() && r.id.length <= 80 && !taken.has(r.id), r.id);
    assert.ok(r.name.trim() && r.name.length <= 160);
    assert.ok(clock.test(r.start) && clock.test(r.end) && r.start <= r.end);
    assert.ok(r.featured_5.length >= 1 && r.featured_5.length <= 8 && r.featured_5.every((v) => v.trim() && v.length <= 80));
  }
});

test('Star Rail gets context, never dates', () => {
  const ours = [{ id: 'a', game: 'hkrpg', pool: 'character', name: 'Version 4.7 Phase II', start: '2026-12-02 12:00:00', end: '2026-12-22 15:00:00', featured_5: ['1'] }];
  const [note] = scheduleNotes(ours, [{ game: 'hkrpg', id: '9', name: 'New Person', kind: 'character', rarity: 5 }], now);
  assert.match(note, /No dates are drafted/);
  assert.match(note, /"Version 4\.7 Phase II", which ends 2026-12-22 15:00:00/);
  assert.doesNotMatch(note, /```|"id"/);
  assert.deepEqual(scheduleNotes(ours, [], now), []);
});

test('says plainly when no Zenless dates can be drafted', () => {
  const stale = scheduleNotes(listEndingDec1, [agent('1701', 'Alpha')], '2027-03-01 00:00:00');
  assert.equal(stale.length, 1);
  assert.match(stale[0], /No dates are drafted/);
  assert.doesNotMatch(stale[0], /```/);
});

test('the notes stay inside the section the automerge workflow copies into the reminder issue', () => {
  const items = [agent('1701', 'Alpha')];
  const notes = scheduleNotes(listEndingDec1, items, now);
  const report = buildReport({ added: [], problems: ['something else'], newFives: ['Alpha (nap)'], notes });
  // catalog-automerge.yml: awk '/^### New 5-star characters/{f=1; print; next} /^### /{f=0} f'
  let inside = false;
  const copied = [];
  for (const line of report.split('\n')) {
    if (/^### New 5-star characters/.test(line)) { inside = true; copied.push(line); continue; }
    if (/^### /.test(line)) inside = false;
    if (inside) copied.push(line);
  }
  const text = copied.join('\n');
  assert.match(text, /Zenless Zone Zero: draft entries/);
  assert.match(text, /"id": "nap-character-2026-12-02"/);
  assert.equal(notes.join('\n').split('\n').filter((l) => /^### /.test(l)).length, 0, 'a note must not start a new section');
  // newFiveStarItems keeps the objects the notes need, newFiveStars still gives the plain list.
  assert.deepEqual(newFiveStarItems([], items), items);
});

test('one list in a new shape does not stop the other', () => {
  const broken = text.replace('weapons: [', 'arms: [');
  const out = trackAll(broken, ours, items);
  assert.equal(out.failures.length, 1);
  assert.match(out.failures[0], /weapon banners were not tracked/);
  assert.ok(out.added.length > 0);
  assert.deepEqual(trackAll(null, ours, items), { added: [], problems: [], failures: [] });
});

test('names from upstream cannot mention or link in the report', () => {
  const report = buildReport({ added: [{ name: 'Hi @someone [x](https://evil.example)', pool: 'character', start: 's', end: 'e' }], problems: [], newFives: ['@other'] });
  assert.ok(!report.includes('@someone') && !report.includes('@other') && !report.includes('evil.example'), report);
});
