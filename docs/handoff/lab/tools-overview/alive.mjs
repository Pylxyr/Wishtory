import { launch, open, settle } from './lib.mjs';
// One question per window: what the question itself holds must not count.
for (const wait of [1500, 6000]) {
  const b = await launch(), { page } = await open(b, { width: 1360, height: 900 }); await settle(page, 1500);
  await page.keyboard.press('Control+3'); await page.waitForTimeout(wait);
  const cdp = await page.context().newCDPSession(page);
  for (let i = 0; i < 3; i++) { await cdp.send('HeapProfiler.collectGarbage'); await page.waitForTimeout(100); }
  const { result: { objectId } } = await cdp.send('Runtime.evaluate', { expression: 'HTMLImageElement.prototype' });
  const { objects } = await cdp.send('Runtime.queryObjects', { prototypeObjectId: objectId });
  const { result: { value } } = await cdp.send('Runtime.callFunctionOn', { objectId: objects.objectId, returnByValue: true, functionDeclaration: `function () { return this.filter((i) => !i.isConnected && /AvatarImg/.test(i.src)).map((i) => i.src.split('_').at(-1) + (i.parentElement ? ' in ' + i.parentElement.className.split(' ')[0] + ' under ' + (() => { let e = i; while (e.parentElement) e = e.parentElement; return e.tagName + '.' + e.className; })() : ' alone')); }` });
  console.log(wait, value.join(' | ') || 'none');
  await Promise.race([b.close(), new Promise((r) => setTimeout(r, 5000))]);
}
process.exit(0);
