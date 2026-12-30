import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pictureNames, wikiPictures } from './update-icons.mjs';

const store = {
  hk4e: {
    character: { 1: { SideIconName: '/ui/UI_AvatarIcon_Side_Shougun.png' }, 2: { SideIconName: '/ui/UI_AvatarIcon_Side_../x.png' }, 3: { SideIconName: '/other/UI_AvatarIcon_Side_A.png' } },
    weapon: { 4: { Icon: '/ui/UI_EquipIcon_Bow_Ullr.png' } }
  },
  nap: { character: { 5: { CircleIcon: '/ui/zzz/IconRoleCircle46.png' } }, weapon: { 6: { ImagePath: '/ui/zzz/Weapon_S_1451.png' } } }
};
const item = (game, kind, id, name) => ({ game, kind, id, name });

test('every item gets the name that Enka has under its id', () => {
  const { names, problems } = pictureNames(store, [
    item('hk4e', 'character', '1', 'Raiden Shogun'), item('hk4e', 'weapon', '4', 'Silverdawn'), item('nap', 'character', '5', 'Agent'),
    item('nap', 'weapon', '6', 'Engine'), item('hkrpg', 'character', '7', 'Star Rail needs no names'), item('hk4e', 'character', '1-504', 'Traveler')
  ]);
  assert.deepEqual(names, { hk4e: { 1: 'Shougun', 4: 'Bow_Ullr' }, nap: { 5: 'IconRoleCircle46', 6: 'Weapon_S_1451' } });
  assert.deepEqual(problems, []);
});

test('what is unknown, or could lead an address somewhere else, is reported and left out', () => {
  const { names, problems } = pictureNames(store, [
    item('hk4e', 'character', '2', 'Odd'), item('hk4e', 'character', '3', 'Elsewhere'), item('hk4e', 'weapon', '9', 'New')
  ]);
  assert.deepEqual(names.hk4e, {});
  assert.deepEqual(problems, ['Odd (2)', 'Elsewhere (3)', 'New (9)']);
});

const HOST = 'https://act-webstatic.hoyoverse.com/event-static-hoyowiki-admin';
const listed = (name, file = name.replace(/[^A-Za-z0-9]/g, '')) => ({ name, picture: `${HOST}/${file}.png` });
const nap = (kind, id, name) => ({ game: 'nap', kind, id, name });

test('Bangboo and W-Engines are asked for small enough to show, faces as they are, and an odd address is left out', () => {
  const { pictures, problems } = wikiPictures({
    agents: [{ name: 'Ellen Joe', picture: `${HOST}/ellen.png\n` }, { name: 'Sunbringer', picture: `${HOST}/moving.gif` }, { name: 'Lighter', picture: `${HOST}/lighter.svg` }],
    engines: [{ name: 'Joyau Doré', picture: 'https://act-upload.hoyoverse.com/event-ugc-hoyowiki/2026/a_1.png' }, { name: 'Box Cutter', picture: 'https://example.com/box.png' }],
    bangboo: [{ id: '54001', picture: `${HOST}/shark.png` }, { id: '54002', picture: `${HOST}/../safety.png` }, { id: null, picture: `${HOST}/nobody.png`, called: 'Nobody' }]
  }, [
    nap('character', '1191', 'Ellen'), nap('character', '1601', 'Sunbringer'), nap('character', '1161', 'Lighter'), nap('weapon', '14001', 'Joyau Dore'), nap('weapon', '14002', 'Box Cutter'),
    nap('bangboo', '54001', 'Sharkboo'), nap('bangboo', '54002', 'Safety'), { game: 'hk4e', kind: 'weapon', id: '1', name: 'Box Cutter' }
  ]);
  const small = '?x-oss-process=image/resize,w_1024';
  assert.deepEqual(pictures, {
    // The app shows no moving picture: the wiki's host hands out the first frame of one as a still PNG.
    agents: { 1191: `${HOST}/ellen.png`, 1601: `${HOST}/moving.gif?x-oss-process=image/format,png` },
    engines: { 14001: `https://act-upload.hoyoverse.com/event-ugc-hoyowiki/2026/a_1.png${small}` },
    bangboo: { 54001: `${HOST}/shark.png${small}` }
  });
  for (const name of ['Lighter', 'Box Cutter', 'Safety']) assert.match(problems.join(), new RegExp(name));
});

test('a picture of the wiki that is as small as Enka’s is not listed, so that it is not stretched over the stage', () => {
  const engines = [{ ...listed('Grill'), width: 156 }, { ...listed('Gemini'), width: 375 }];
  const catalog = [nap('weapon', '1', 'Grill'), nap('weapon', '2', 'Gemini')];
  const { pictures, problems } = wikiPictures({ agents: [], engines, bangboo: [] }, catalog, { engines: { 1: `${HOST}/Grill.png` } });
  assert.deepEqual(Object.keys(pictures.engines), ['2']);
  assert.match(problems.join(), /Grill.*156/);
});

test('agents are found under their full names, two Billys and two Anbys each with their own face', () => {
  const agents = [
    'Billy Kid', 'Starlight - Billy', 'Anby Demara', 'Soldier 0 - Anby', 'Von Lycaon', 'Orphie Magnusson & "Magus"', 'Nekomiya Mana',
    'Alexandrina Sebastiane', 'Luciana de Montefio', 'Lucia', 'Billy the Second', 'Seth Lowell', 'Severian Lowell'
  ].map((name) => listed(name));
  const catalog = Object.entries({
    1081: 'Billy', 1531: 'Starlight - Billy', 1011: 'Anby', 1381: 'Soldier 0 - Anby', 1141: 'Lycaon', 1301: 'Orphie & Magus', 1021: 'Nekomata',
    1211: 'Rina', 1151: 'Lucy', 1451: 'Lucia', 1271: 'Seth', 1631: 'Severian', 1999: 'Newcomer'
  }).map(([id, name]) => nap('character', id, name));
  const before = { agents: { 1999: `${HOST}/before.png` }, engines: {}, bangboo: {} };
  const { pictures, problems } = wikiPictures({ agents, engines: [], bangboo: [] }, catalog, before);
  const face = Object.fromEntries(Object.entries(pictures.agents).map(([id, url]) => [id, url.slice(HOST.length + 1, -4)]));
  assert.deepEqual(face, {
    1011: 'AnbyDemara', 1021: 'NekomiyaMana', 1081: 'BillyKid', 1141: 'VonLycaon', 1151: 'LucianadeMontefio', 1211: 'AlexandrinaSebastiane',
    1271: 'SethLowell', 1301: 'OrphieMagnussonMagus', 1381: 'Soldier0Anby', 1451: 'Lucia', 1531: 'StarlightBilly', 1631: 'SeverianLowell', 1999: 'before'
  });
  // A third Billy that the catalog does not have yet must not take the face of the first.
  assert.match(problems.join(), /Billy the Second/);
});

test('every name in the list of the app is a plain one', () => {
  const icons = JSON.parse(readFileSync(new URL('../src/data/icons.json', import.meta.url), 'utf8'));
  for (const names of [icons.genshin_icons, icons.zenless_icons]) for (const name of Object.values(names)) assert.match(name, /^[A-Za-z0-9_]+$/);
  const folders = /^https:\/\/(act-webstatic\.hoyoverse\.com\/event-static-hoyowiki-admin|act-upload\.hoyoverse\.com\/event-ugc-hoyowiki)(\/\w[\w.-]*)+(\.(png|jpg|webp)(\?x-oss-process=image\/resize,w_1024)?|\.gif\?x-oss-process=image\/format,png)$/;
  for (const urls of Object.values(icons.zenless_wiki)) for (const url of Object.values(urls)) assert.match(url, folders);
});
