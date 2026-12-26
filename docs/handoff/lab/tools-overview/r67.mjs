import { readFileSync, writeFileSync } from 'node:fs';
let c = readFileSync('e2e/overview.mjs', 'utf8');
const a = "check('nobody stands under the name of somebody else for long'";
if (!c.includes(a)) throw new Error('at');
c = c.replace(a, () => `check('a picture that was here before fades in like any other, and turns round where it is', { width: 1360, pictures: true }, async (page) => {
  await settled(page);
  for (const name of ['Weapon', 'Character']) { await pool(page, name).click(); await sleep(50); await settled(page); }
  const seen = await page.evaluate(async () => {
    const frame = () => new Promise((done) => { requestAnimationFrame(done); }), place = document.querySelector('#pool-stage .art');
    const faded = (picture) => picture.getAnimations().filter((one) => one.playState !== 'finished' && one.effect.getKeyframes().some((key) => 'opacity' in key));
    const [was] = place.querySelectorAll('.picture');
    document.getElementById('pool-stage-tab-weapon').click();
    while (!place.querySelector('.picture.visible.thing')) await frame();
    const comes = place.querySelector('.picture.visible.thing');
    getComputedStyle(comes).opacity;
    const fades = faded(comes).length;
    // Both are held in the middle, and then the first pool is chosen again.
    while (!faded(was).length) await frame();
    for (const one of [...faded(was), ...faded(comes)]) { one.pause(); one.currentTime = 120; }
    const middle = Number(getComputedStyle(was).opacity);
    document.getElementById('pool-stage-tab-character').click();
    while (!was.matches('.visible') || !faded(was).some((one) => one.playState === 'running')) { if (!was.isConnected || (was.matches('.visible') && getComputedStyle(was).opacity === '1')) break; await frame(); }
    return { fades, middle, goesOnFrom: Number(faded(was).at(-1)?.effect.getKeyframes()[0].opacity ?? getComputedStyle(was).opacity) };
  });
  assert.equal(seen.fades, 1);
  assert.ok(seen.middle > 0.05 && seen.middle < 0.95, \`in the middle it is at \${seen.middle}\`);
  assert.ok(Math.abs(seen.goesOnFrom - seen.middle) < 0.02, \`it was at \${seen.middle} and goes on from \${seen.goesOnFrom}\`);
});

` + a);
writeFileSync('e2e/overview.mjs', c);
