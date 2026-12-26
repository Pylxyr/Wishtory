import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a.slice(0, 120)); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["what.closest('#pool-stage')).map((what) => what.className),\n      pictures: document.querySelectorAll('#pool-stage .picture').length", "what.closest('.stages')).map((what) => what.className),\n      pictures: document.querySelectorAll('.stages .picture').length // nobody is left who leaves"],
["check('a small picture whose colours cannot be read has the emblem behind it'", `check('the print of a small picture leaves with it', engines, async (page) => {
  await becomes(async () => (await ink(page)).filter((share) => share > 0.1).length, 2);
  const left = await page.evaluate(() => new Promise((done) => {
    document.getElementById('pool-stage-tab-standard').click();
    const look = () => {
      const all = [...document.querySelectorAll('.stages > [data-leaves] canvas')];
      if (all.length < 2) { requestAnimationFrame(look); return; }
      done(all.map((canvas) => canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data.some((v, i) => i % 4 === 3 && v > 0)));
    };
    look();
  }));
  assert.deepEqual(left, [true, true]);
});

check('a small picture whose colours cannot be read has the emblem behind it'`]]);
edit('e2e/out/mutate.mjs', [
["['a key changes the pictures', U + 'Art.svelte', \"if (!motionOn() || answersKey())\", 'if (!motionOn())'],", "['a key changes the pictures', U + 'leave.ts', 'motionOn() && !answersKey() ? MELT', 'motionOn() ? MELT'],\n  ['the print of a small picture leaves', U + 'leave.ts', \"if (drawn) part.querySelector\", 'if (!drawn) part.querySelector'],"],
["['without animations', U + 'Art.svelte', \"if (!motionOn() || answersKey())\", 'if (answersKey())'],", "['without animations', U + 'leave.ts', 'motionOn() && !answersKey() ? MELT', '!answersKey() ? MELT'],"]]);
