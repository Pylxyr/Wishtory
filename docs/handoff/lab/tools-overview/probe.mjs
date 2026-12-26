const get = async (u) => { try { const r = await fetch(u); return r; } catch (e) { return { status: String(e) }; } };
for (const p of ['store/characters.json', 'store/gi/avatars.json', 'store/gi/characters.json', 'store/gi/weapons.json', 'store/weapons.json']) {
  const r = await get('https://raw.githubusercontent.com/EnkaNetwork/API-docs/master/' + p); console.log(p, r.status);
  if (r.status !== 200) continue;
  const t = await r.text(); console.log(t.length);
  const j = JSON.parse(t); for (const id of ['10000149', '10000147', '10000136', '15517', '12517', '14525']) if (j[id]) console.log(id, JSON.stringify(j[id]).slice(0, 400));
  console.log(Object.keys(j).slice(-6));
}
for (const n of ['Anastasya', 'Danica', 'Mitya', 'Anastasia', 'Tsaritsa']) for (const k of ['UI_Gacha_AvatarImg_', 'UI_AvatarIcon_', 'UI_Costume_']) { const r = await get(`https://enka.network/ui/${k}${n}.png`); console.log(k + n, r.status, r.headers?.get('content-length')); }
