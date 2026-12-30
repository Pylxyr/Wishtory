import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { buildItems, getJSON, notAdded } from './update-catalog.mjs';
import { loadBangboo } from './zenless-wiki.mjs';

const sources = {
  giLocs: { en: { 1: 'Kamisato Ayaka', 2: 'Cool Steel' } },
  giAvatars: { 10000002: { QualityType: 'QUALITY_ORANGE', NameTextMapHash: 1, Element: 'Ice' } },
  giWeapons: { 11101: { Rarity: 3, NameTextMapHash: 2 } },
  paimonCharacters: ['kamisato_ayaka'],
  paimonWeapons: { cool_steel: { id: 'cool_steel', name: 'Cool Steel' } },
  hsrLocs: { en: { '123': 'March 7th', '456': 'Passkey' } },
  hsrAvatars: { 1001: { Rarity: 4, AvatarName: { Hash: '123' }, Element: 'Ice', AvatarBaseType: 'Knight' } },
  hsrWeapons: { 2001: { Rarity: 3, EquipmentName: { Hash: '456' } } },
  zzzLocs: { en: { Agent_Anby: 'Anby', WEngine: 'Vortex' } },
  zzzAvatars: { 1011: { Rarity: 4, Name: 'Agent_Anby', ElementTypes: ['Elec'], ProfessionType: 'Stun' } },
  zzzWeapons: { 2001: { Rarity: 4, ItemName: 'WEngine', ProfessionType: 'Attack' } }
};
const fixtureMinimum = { hk4e: 1, hkrpg: 1, nap: 1 };

test('normalizes all three games and preserves exact Paimon keys', () => {
  const items = buildItems(sources, [], fixtureMinimum);
  assert.equal(items.length, 6);
  assert.deepEqual(items.find(x => x.id === '10000002').traits, { element: 'cryo' });
  assert.equal(items.find(x => x.id === '10000002').paimon_key, 'kamisato_ayaka');
  assert.equal(items.find(x => x.id === '11101').paimon_key, 'cool_steel');
  assert.deepEqual(items.find(x => x.game === 'hkrpg' && x.kind === 'character').traits, { element: 'ice', path: 'preservation' });
  assert.deepEqual(items.find(x => x.game === 'nap' && x.kind === 'character').traits, { element: 'electric', specialty: 'stun' });
  assert.equal(items.find(x => x.game === 'nap' && x.kind === 'character').rarity, 5);
});

test('retains known items when an upstream dataset drops an old record', () => {
  const retired = { game: 'hkrpg', id: '9999', name: 'Retired Light Cone', aliases: [], rarity: 4, kind: 'light_cone', traits: {}, paimon_key: null };
  const items = buildItems(sources, [retired], fixtureMinimum);
  assert.ok(items.some(x => x.id === '9999' && x.name === 'Retired Light Cone'));
});

test('ignores non-playable Genshin avatar rows with no element sentinel', () => {
  const withPlaceholder = {
    ...sources,
    giAvatars: {
      ...sources.giAvatars,
      10009999: { QualityType: 'QUALITY_ORANGE', NameTextMapHash: 1, Element: 'none' }
    }
  };
  const items = buildItems(withPlaceholder, [], fixtureMinimum);
  assert.deepEqual(items.filter(item => item.game === 'hk4e' && item.kind === 'character').map(item => item.id), ['10000002']);
});

test('normalizes the new Star Rail Elation path', () => {
  const withElation = {
    ...sources,
    hsrLocs: { en: { ...sources.hsrLocs.en, '789': 'Sparxie' } },
    hsrAvatars: {
      ...sources.hsrAvatars,
      1501: { Rarity: 5, AvatarName: { Hash: '789' }, Element: 'Fire', AvatarBaseType: 'Elation' }
    }
  };
  const sparxie = buildItems(withElation, [], fixtureMinimum).find(item => item.name === 'Sparxie');
  assert.deepEqual(sparxie.traits, { element: 'fire', path: 'elation' });
});

test('normalizes the Zenless Physics element spelling', () => {
  const withPhysics = {
    ...sources,
    zzzLocs: { en: { ...sources.zzzLocs.en, Agent_Trigger: 'Trigger' } },
    zzzAvatars: {
      ...sources.zzzAvatars,
      1151: { Rarity: 4, Name: 'Agent_Trigger', ElementTypes: ['Physics'], ProfessionType: 'Attack' }
    }
  };
  const trigger = buildItems(withPhysics, [], fixtureMinimum).find(item => item.name === 'Trigger');
  assert.equal(trigger.traits.element, 'physical');
});

test('keeps the standard element for Zenless variant attributes and accepts newer elements', () => {
  const withNewElements = {
    ...sources,
    zzzLocs: { en: { ...sources.zzzLocs.en, Agent_Miyabi: 'Miyabi', Agent_Velina: 'Velina', Agent_Remielle: 'Remielle' } },
    zzzAvatars: {
      ...sources.zzzAvatars,
      1091: { Rarity: 4, Name: 'Agent_Miyabi', ElementTypes: ['FireFrost', 'Ice'], ProfessionType: 'Anomaly' },
      1201: { Rarity: 4, Name: 'Agent_Velina', ElementTypes: ['Wind'], ProfessionType: 'Anomaly' },
      1581: { Rarity: 4, Name: 'Agent_Remielle', ElementTypes: ['Lumen'], ProfessionType: 'Anomaly' }
    }
  };
  const items = buildItems(withNewElements, [], fixtureMinimum);
  assert.equal(items.find(item => item.name === 'Miyabi').traits.element, 'ice');
  assert.equal(items.find(item => item.name === 'Velina').traits.element, 'wind');
  assert.equal(items.find(item => item.name === 'Remielle').traits.element, 'lumen');
});

test('normalizes the new Zenless Armorer specialty', () => {
  const withArmorer = {
    ...sources,
    zzzLocs: { en: { ...sources.zzzLocs.en, Agent_Claret: 'Claret' } },
    zzzAvatars: {
      ...sources.zzzAvatars,
      1611: { Rarity: 4, Name: 'Agent_Claret', ElementTypes: ['Elec'], ProfessionType: 'Armorer' }
    }
  };
  const claret = buildItems(withArmorer, [], fixtureMinimum).find(item => item.name === 'Claret');
  assert.equal(claret.traits.specialty, 'armorer');
});

test('rejects incomplete or malformed upstream data instead of publishing it', () => {
  assert.throws(() => buildItems({ ...sources, zzzAvatars: {}, zzzWeapons: {} }, [], fixtureMinimum), /incomplete for nap/);
  const bad = { ...sources, hsrAvatars: { ...sources.hsrAvatars, 1001: { ...sources.hsrAvatars['1001'], AvatarBaseType: 'UnknownPath' } } };
  assert.throws(() => buildItems(bad, [], fixtureMinimum), /missing traits/);
});

test('the Bangboo stand behind everything else of Zenless', () => {
  // Installed apps look for a picture by name and take the first item of that name.
  const bangboo = [{ id: '54016', name: 'Anby', rarity: 5 }, { id: '54001', name: 'Sharkboo', rarity: 4 }];
  const items = buildItems({ ...sources, bangboo }, [], fixtureMinimum);
  assert.deepEqual(items.filter((i) => i.game === 'nap').map((i) => `${i.kind} ${i.name}`),
    ['character Anby', 'weapon Vortex', 'bangboo Anby', 'bangboo Sharkboo']);
});

test('a name the shipped list has twice leads to the item it has always led to, and Robin of Zenless to the agent', async () => {
  const { items } = JSON.parse(await readFile(new URL('../catalog/catalog.json', import.meta.url), 'utf8'));
  const named = Map.groupBy(items, (i) => `${i.game} ${i.name}`);
  const first = [...named].filter(([, same]) => same.length > 1).map(([name, [one]]) => `${name}: ${one.kind} ${one.id}`);
  // A name that is new here is a decision: which item is it that apps which know only the name should show?
  assert.deepEqual(first, [
    'hk4e Traveler (Anemo): character 10000005-504',
    'hk4e Traveler (Cryo): character 10000005-505',
    'hk4e Traveler (Dendro): character 10000005-508',
    'hk4e Traveler (Electro): character 10000005-507',
    'hk4e Traveler (Geo): character 10000005-506',
    'hk4e Traveler (Hydro): character 10000005-503',
    'hk4e Traveler (Pyro): character 10000005-502',
    'hkrpg March 7th: character 1001',
    'hkrpg Trailblazer: character 8001',
    'nap Robin: character 1661'
  ]);
});

const reply = (status, body = {}) => ({ ok: status < 400, status, json: async () => body });

test('a token rejected with 401 is retried once without it', async () => {
  const seen = [];
  const fetchImpl = async (url, { headers }) => {
    seen.push(headers.authorization);
    return headers.authorization ? reply(401) : reply(200, { ok: true });
  };
  const data = await getJSON('https://api.github.com/repos/x/y/contents', { env: { GITHUB_TOKEN: 't' }, fetchImpl });
  assert.deepEqual(data, { ok: true });
  assert.deepEqual(seen, ['Bearer t', undefined]);
});

test('the token is never sent to the raw file host, and other failures still abort', async () => {
  const seen = [];
  await getJSON('https://raw.githubusercontent.com/x/y/z.json', { env: { GITHUB_TOKEN: 't' }, fetchImpl: async (u, { headers }) => (seen.push(headers.authorization), reply(200)) });
  assert.deepEqual(seen, [undefined]);
  await assert.rejects(getJSON('https://api.github.com/a', { env: { GITHUB_TOKEN: 't' }, fetchImpl: async () => reply(403) }), /403/);
});

// The wiki and UIGF as they answer, with a few entries. `lists` holds what each language lists, by the wiki's page number.
function stubSources({ lists, numbers, pages = {} }) {
  return async (url, init = {}) => {
    const { host, searchParams } = new URL(url);
    if (host === 'api.uigf.org') return reply(200, numbers);
    if (host === 'sg-wiki-api-static.hoyolab.com') {
      const rank = pages[searchParams.get('entry_page_id')];
      const info = { list: [{ key: 'Bezeichnung', value: ['x'] }, ...(rank ? [{ key: 'Seltenheit', value: [`<p>${rank}</p>`] }] : [])] };
      return reply(200, { retcode: 0, data: { page: { modules: [{ components: [{ component_id: 'baseInfo', data: JSON.stringify(info) }] }] } } });
    }
    const list = Object.entries(lists[init.headers['x-rpc-language']] ?? {}).map(([page, [name, rank]]) => ({
      entry_page_id: page, name, icon_url: `https://act-upload.hoyoverse.com/event-ugc-hoyowiki/${page}.png`,
      filter_values: rank ? { bangboo_rarity: { values: [rank] } } : {}
    }));
    return reply(200, { retcode: 0, data: { list, total: String(list.length) } });
  };
}
const withBangboo = async (answers, old = []) => {
  const { bangboo, problems } = await loadBangboo({ fetchImpl: stubSources(answers) });
  const items = buildItems({ ...sources, bangboo }, old, fixtureMinimum);
  return { items: items.filter((i) => i.kind === 'bangboo'), all: items, problems: [...problems, ...notAdded(bangboo, old)] };
};
const found = (items) => items.map((i) => `${i.id} ${i.name} ${i.rarity}`).sort();

test('every Bangboo gets the number of the game, from whatever language has it, and the name of the wiki first', async () => {
  const { items, all, problems } = await withBangboo({
    lists: {
      'en-us': { 1: ['Robin', 'S'], 2: ['Pom-Pom', 'A'], 4: ['Nobody Boo', 'A'], 5: ['Shark-boo!', 'S'] },
      'zh-cn': { 1: ['罗宾', 'S'], 2: ['「帕姆」', 'A'] },
      'de-de': { 3: ['Sprout', 'S'] }
    },
    // The English list has one number for a name, so the agent has taken the place of the Bangboo of the same name.
    numbers: { en: { Robin: 1661, 'Working Title': 54001, Sprout: 54021 }, chs: { 罗宾: 54016, '「帕姆」': 54025, Sharkboo: 54001 }, de: { Sprout: 54021 } }
  });
  assert.deepEqual(found(items), ['54001 Shark-boo! 5', '54016 Robin 5', '54021 Sprout 5', '54025 Pom-Pom 4']);
  assert.match(problems.join(), /Nobody Boo.*number/);
  // Apps that are installed today refuse the whole list over a field they do not know.
  assert.deepEqual(Object.keys(items[0]).sort(), Object.keys(all.find((i) => i.kind === 'character')).sort());
});

test('the rank comes from a list in any language, then from the page of the item, never from the number', async () => {
  const { items, problems } = await withBangboo({
    lists: { 'en-us': { 1: ['Devilboo', 'A'], 2: ['Booltergeist'], 3: ['Sleepwalkerboo'], 4: ['Silent'] }, 'ja-jp': { 2: ['ぼー', 'A'] } },
    numbers: { en: { Devilboo: 54003, Booltergeist: 53021, Sleepwalkerboo: 54024, Silent: 54030 } },
    pages: { 3: 'S' }
  });
  assert.deepEqual(found(items), ['53021 Booltergeist 4', '54003 Devilboo 4', '54024 Sleepwalkerboo 5']);
  assert.match(problems.join(), /Silent.*rank/);
});

test('a rank that was corrected by hand wins over the wiki', async () => {
  const { items } = await withBangboo({ lists: { 'en-us': { 1: ['Pom-Pom', 'S'] } }, numbers: { en: { 'Pom Pom': 54025 } } });
  assert.deepEqual(found(items), ['54025 Pom-Pom 4']);
});

test('a source that is gone or talks nonsense keeps the Bangboo that are there, and all else is updated', async () => {
  const kept = { game: 'nap', id: '54001', name: 'Sharkboo', aliases: [], rarity: 5, kind: 'bangboo', traits: {}, paimon_key: null };
  const gone = async () => reply(503);
  const refusing = async () => reply(200, { retcode: -1, message: 'no' });
  const noNumbers = stubSources({ lists: { 'en-us': { 1: ['Sharkboo', 'S'] } }, numbers: 'under maintenance' });
  for (const fetchImpl of [gone, refusing, noNumbers]) {
    const { bangboo, problems } = await loadBangboo({ fetchImpl });
    const items = buildItems({ ...sources, bangboo }, [kept], fixtureMinimum);
    assert.equal(items.length, 7);
    assert.match(problems.join(), /Bangboo were not updated/);
  }
});
