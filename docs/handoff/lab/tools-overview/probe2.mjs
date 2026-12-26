import { readFileSync, writeFileSync } from 'node:fs';
const J = async (u) => { const r = await fetch(u); return r.ok ? r.json() : console.log(u, r.status); };
const size = async (u) => { const r = await fetch(u); if (!r.ok) return r.status; const b = Buffer.from(await r.arrayBuffer()); return b.toString('ascii', 1, 4) === 'PNG' ? `${b.readUInt32BE(16)}x${b.readUInt32BE(20)} ${(b.length / 1024) | 0}k` : `${b.length}?`; };
const S = 'https://raw.githubusercontent.com/EnkaNetwork/API-docs/master/store/', E = 'https://enka.network/ui/';
const za = await J(S + 'zzz/avatars.json'), zw = await J(S + 'zzz/weapons.json');
console.log(za && Object.entries(za).slice(-2).map((e) => JSON.stringify(e).slice(0, 300)), zw && Object.entries(zw).slice(-3).map((e) => JSON.stringify(e).slice(0, 200)));
const t = JSON.parse(readFileSync('../../src/data/icons.json')); console.log(Object.keys(t), Object.entries(t.zenless_icons).filter(([k]) => /^14/.test(k)).slice(0, 3), Object.entries(t.zenless_icons).filter(([k]) => /^5/.test(k)).slice(0, 3));
for (const u of ['UI_Gacha_AvatarImg_Anastasya.png', 'UI_Gacha_AvatarImg_Danica.png', 'UI_Gacha_AvatarImg_Albedo.png', 'UI_Gacha_EquipIcon_Bow_Ullr.png', 'UI_Gacha_EquipIcon_Claymore_Anchor.png', 'UI_EquipIcon_Bow_Ullr.png', 'UI_EquipIcon_Bow_Ullr_Awaken.png', 'zzz/Weapon_S_1451.png', 'zzz/Weapon_S_1451_High.png', 'zzz/Weapon_S_1451High.png', 'zzz/IconRole1451.png', 'zzz/IconRole60.png', 'hsr/SpriteOutput/AvatarDrawCard/1005.png', 'hsr/SpriteOutput/LightConeMaxFigures/23000.png'].concat(Object.values(t.zenless_icons).slice(0, 2).map((n) => `zzz/${n}.png`))) console.log(u, await size(E + u));
const cat = JSON.parse(readFileSync('../../catalog/catalog.json')).items.filter((i) => i.kind === 'bangboo'); console.log(cat.length, cat.slice(0, 3));
