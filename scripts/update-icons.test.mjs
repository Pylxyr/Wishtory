import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pictureNames } from './update-icons.mjs';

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

test('every name in the list of the app is a plain one', () => {
  const icons = JSON.parse(readFileSync(new URL('../src/data/icons.json', import.meta.url), 'utf8'));
  for (const names of [icons.genshin_icons, icons.zenless_icons]) for (const name of Object.values(names)) assert.match(name, /^[A-Za-z0-9_]+$/);
});
