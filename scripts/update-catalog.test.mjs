import test from 'node:test';
import assert from 'node:assert/strict';
import { buildIcons, buildItems, getJSON, loadSources } from './update-catalog.mjs';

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

const build = (source, old = []) => {
  const report = { failures: [], warnings: [] };
  return { items: buildItems(source, old, fixtureMinimum, report), report };
};
const full = build(sources).items;

test('a game with incomplete data keeps its old items, and the other games are still updated', () => {
  const { items, report } = build({ ...sources, zzzAvatars: {}, zzzWeapons: {} }, full);
  assert.equal(report.failures.length, 1);
  assert.match(report.failures[0], /Zenless Zone Zero .* was not updated.*incomplete/);
  assert.equal(items.length, full.length);
});

test('a source that changed shape stops only its game', () => {
  const { items, report } = build({ ...sources, hsrLocs: {} });
  assert.match(report.failures.join(), /Star Rail .* was not updated/);
  assert.deepEqual([...new Set(items.map(i => i.game))], ['hk4e', 'nap']);
});

test('a value released apps refuse leaves the item out, or as it was, with a warning', () => {
  const bad = { ...sources, hsrAvatars: { 1001: { ...sources.hsrAvatars['1001'], AvatarBaseType: 'UnknownPath' } } };
  const fresh = build(bad);
  assert.ok(!fresh.items.some(i => i.game === 'hkrpg' && i.id === '1001'));
  assert.match(fresh.report.warnings.join(), /March 7th.*path "UnknownPath".*left out.*app release/);
  const kept = build(bad, full);
  assert.equal(kept.items.find(i => i.game === 'hkrpg' && i.id === '1001').traits.path, 'preservation');
  assert.match(kept.report.warnings.join(), /old entry is kept/);
});

test('a new element is a warning, not a catalog entry', () => {
  const { items, report } = build({ ...sources, zzzAvatars: { 1011: { ...sources.zzzAvatars['1011'], ElementTypes: ['Void'] } } });
  assert.ok(!items.some(i => i.game === 'nap' && i.id === '1011'));
  assert.match(report.warnings.join(), /element "void"/);
});

test('an unreadable source is reported and the rest are loaded', async () => {
  const report = { failures: [] };
  const out = await loadSources(report, async url => {
    if (url.includes('/hsr/') || url.includes('characterData')) throw new Error('boom');
    return url.includes('paimon') ? {} : { en: {} };
  });
  assert.equal(out.hsrAvatars, undefined);
  assert.ok(out.giAvatars && out.zzzLocs);
  assert.deepEqual(out.paimonCharacters, []);
  assert.equal(report.failures.length, 4);
});

const pictured = {
  ...sources,
  giAvatars: { 10000002: { ...sources.giAvatars['10000002'], SideIconName: '/ui/UI_AvatarIcon_Side_Ayaka.png' } },
  giWeapons: { 11101: { ...sources.giWeapons['11101'], Icon: '/ui/UI_EquipIcon_Sword_Blunt.png' } },
  zzzAvatars: { 1011: { ...sources.zzzAvatars['1011'], CircleIcon: '/ui/zzz/IconRoleCircle01.png' } },
  zzzWeapons: { 2001: { ...sources.zzzWeapons['2001'], ImagePath: '/ui/zzz/Weapon_S_1.png' } }
};

test('the picture table is read from the same upstream files and keeps what upstream dropped', () => {
  const old = { element_by_name: { gone: 'geo' }, genshin_icons: { 999: 'Old', 11101: 'Stale' }, zenless_icons: {} };
  assert.deepEqual(buildIcons(pictured, full, old), {
    element_by_name: { gone: 'geo', 'kamisato ayaka': 'cryo' },
    genshin_icons: { 999: 'Old', 11101: 'Sword_Blunt', 10000002: 'Ayaka' },
    zenless_icons: { 1011: 'IconRoleCircle01', 2001: 'Weapon_S_1' }
  });
});

test('a picture path that is not a plain name is not taken', () => {
  const hostile = { ...pictured, giWeapons: { 11101: { Icon: '/ui/UI_EquipIcon_../../x.png' } } };
  assert.equal(buildIcons(hostile, full).genshin_icons['11101'], undefined);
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
