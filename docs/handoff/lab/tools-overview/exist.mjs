import { readFileSync } from 'node:fs';
const t = JSON.parse(readFileSync('src/data/icons.json')).genshin_icons, items = JSON.parse(readFileSync('catalog/catalog.json')).items.filter((i) => i.game === 'hk4e' && t[i.id]);
const jobs = items.flatMap((i) => (i.kind === 'character' ? ['UI_Gacha_AvatarImg_', 'UI_AvatarIcon_'] : i.rarity > 3 ? ['UI_Gacha_EquipIcon_', 'UI_EquipIcon_'] : ['UI_EquipIcon_']).map((p) => [i, p + t[i.id]]));
const miss = []; await Promise.all(Array.from({ length: 6 }, async () => { for (let j; (j = jobs.pop());) { const r = await fetch(`https://enka.network/ui/${j[1]}.png`, { method: 'HEAD' }).catch((e) => ({ status: String(e) })); if (r.status !== 200) miss.push(`${j[0].name} ${j[0].rarity} ${j[1]} ${r.status}`); } }));
console.log(items.length, 'missing', miss);
