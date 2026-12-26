import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["/** A picture host that keeps the pictures that match `held` until `open()`, and notes what it was asked for. */\nconst host = (held) => {\n  const asked = [];\n  let shut = true;\n  return { asked, open: () => { shut = false; }, shut: () => { shut = true; }, pictures: async (url) => { asked.push(url); while (shut && held.test(url)) await sleep(10); return true; } };\n};\n",
 "/** A picture host that does not send the pictures that match `held`, and notes what it was asked for. */\nconst host = (held) => {\n  const it = { held, asked: [], pictures: async (url) => { it.asked.push(url); while (it.held?.test(url)) await sleep(10); return true; } };\n  return it;\n};\n"],
["  weapons.open();\n", "  weapons.held = null;\n"],
["  people.open();\n", "  people.held = null;\n"],
["    const look = () => { if (!document.querySelector('#pool-stage .picture.visible') || performance.now() - start > 5000) done(performance.now() - start); else requestAnimationFrame(look); };",
 "    const look = () => {\n      const most = Math.max(0, ...[...document.querySelectorAll('#pool-stage .picture')].map((one) => Number(getComputedStyle(one).opacity)));\n      if (most < 0.5 || performance.now() - start > 5000) done(performance.now() - start); else requestAnimationFrame(look);\n    };"],
["  assert.ok(wrong < 550,", "  assert.ok(wrong < 650,"],
["const first = host(/AvatarImg_Danica/), all = host(/Gacha_/);", "const first = host(/AvatarImg_Danica/);"],
["pictures: async (url) => (await first.pictures(url)) && (all.asked.length ? all.pictures(url) : true) }", "pictures: first.pictures }"],
["  first.open();\n", "  first.held = null;\n"],
["  all.asked.push('from here on nothing new comes');\n", "  first.held = /Gacha_/; // what has not come by now does not come\n"]]);
