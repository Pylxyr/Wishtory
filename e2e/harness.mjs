// Shared by shots.mjs and smoke.mjs: starts the Svelte window on the mock backend and opens it in Chromium.
// PW_CHROMIUM=/path/to/chrome uses that browser instead of Playwright's own; PW_NO_SANDBOX=1 (or running as
// root, as in many containers) adds --no-sandbox.
import { chromium } from 'playwright';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { crc32, deflateSync } from 'node:zlib';

const root = fileURLToPath(new URL('..', import.meta.url));
const PORT = Number(process.env.E2E_PORT || 1421);

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Starts Vite with VITE_MOCK=1 and waits until it answers. `stop()` ends it for good. */
export async function startApp() {
  if (process.env.E2E_URL) return { url: process.env.E2E_URL, stop() {} }; // one that is already running
  // `node vite.js` rather than `npx vite`: killing npx would leave the real server running on the port.
  const vite = spawn(process.execPath, [`${root}node_modules/vite/bin/vite.js`, '--port', String(PORT), '--strictPort', '--host', '127.0.0.1'], {
    cwd: root, env: { ...process.env, VITE_MOCK: '1' }, stdio: 'ignore'
  });
  process.on('exit', () => vite.kill()); // also when a check throws or the browser is missing
  let exited = false;
  vite.on('exit', () => { exited = true; });
  const url = `http://127.0.0.1:${PORT}`;
  for (let i = 0; i < 120; i++) {
    if (exited) throw new Error(`Vite exited early (is port ${PORT} taken? set E2E_PORT)`);
    try { if ((await fetch(url)).ok) return { url, stop: () => vite.kill() }; } catch { /* not up yet */ }
    await sleep(500);
  }
  vite.kill();
  throw new Error('Vite did not start in time');
}

async function launch() {
  const sandbox = process.env.PW_NO_SANDBOX || (process.getuid && process.getuid() === 0);
  return chromium.launch({ executablePath: process.env.PW_CHROMIUM || undefined, args: sandbox ? ['--no-sandbox', '--disable-gpu'] : [] });
}

/** A picture for an address: an ellipse on nothing, in a colour of its own, with the proportions of the real files. */
const SHAPES = [
  [/UI_Gacha_AvatarImg_/, 512, 256], [/AvatarDrawCard/, 512, 512], [/IconRole\d/, 270, 476], [/characters\/full/, 512, 256],
  [/UI_Gacha_EquipIcon_/, 128, 256], [/LightConeMaxFigures/, 226, 315], [/zzz\/Weapon_/, 156, 156], [/./, 64, 64]
];
const drawn = new Map();
function draw(url) {
  if (drawn.has(url)) return drawn.get(url);
  const [, width, height] = SHAPES.find(([name]) => name.test(url)), colour = crc32(url), rows = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    if (((x + 0.5) / width - 0.5) ** 2 + ((y + 0.5) / height - 0.5) ** 2 > 0.25) continue;
    rows.writeUInt32BE(((colour | 0x404040ff) >>> 0), y * (width * 4 + 1) + 1 + x * 4);
  }
  const part = (name, data) => {
    const named = Buffer.concat([Buffer.from(name), data]), out = Buffer.alloc(named.length + 8);
    out.writeUInt32BE(data.length); named.copy(out, 4); out.writeUInt32BE(crc32(named), named.length + 4);
    return out;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width); head.writeUInt32BE(height, 4); head.set([8, 6], 8);
  const png = Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part('IHDR', head), part('IDAT', deflateSync(rows)), part('IEND', Buffer.alloc(0))]);
  drawn.set(url, png);
  return png;
}

/**
 * A window of its own, with nothing saved from another. `prefs` are saved choices (see `state/prefs`), `store` other
 * entries of the storage such as `{ 'wishtory.page': 'history' }`, `init` a script that runs before the app, for example
 * to set `__wishtoryMock`. `errors` fills with what the page reports.
 *
 * Nothing is loaded from the network. Without `pictures` their hosts are offline and initials stand in; with `true` every
 * picture is there, drawn here in the real proportions; a function is asked with the address, answers whether the host has
 * it, and may take its time.
 */
export async function openWindow(browser, { width = 1360, height = 900, scheme = 'dark', still = false, pictures = false, prefs, store = {}, init } = {}) {
  const context = await browser.newContext({ viewport: { width, height }, colorScheme: scheme, reducedMotion: still ? 'reduce' : 'no-preference' });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => m.type() === 'error' && !/enka|githubusercontent|ERR_|Failed to load resource/.test(m.text()) && errors.push(m.text()));
  // What Svelte only warns about is a mistake too: a value that is read after its component is gone, for one.
  page.on('console', (m) => m.type() === 'warning' && /svelte/.test(m.text()) && errors.push(m.text()));
  await page.route(/enka\.network|githubusercontent/, async (route) => {
    if (!pictures) return route.abort();
    const url = route.request().url(), there = pictures === true || await pictures(url);
    // The window can be closed by now.
    return route.fulfill(there ? { contentType: 'image/png', body: draw(url), headers: { 'access-control-allow-origin': '*' } } : { status: 404 }).catch(() => {});
  });
  await page.addInitScript((entries) => {
    if (sessionStorage.getItem('seeded')) return; // a reload keeps what the page saved
    sessionStorage.setItem('seeded', '1');
    for (const [key, value] of entries) localStorage.setItem(key, value);
  }, Object.entries(prefs ? { 'wishtory.prefs.v1': JSON.stringify(prefs), ...store } : store));
  await page.addInitScript(() => { // a test never reads or replaces what the person has copied
    let copied = '';
    Object.defineProperty(navigator, 'clipboard', { value: { writeText: async (text) => { copied = String(text); }, readText: async () => copied } });
  });
  if (init) await page.addInitScript(init);
  return { context, page, errors };
}

export async function openBrowser(options) {
  const browser = await launch();
  return { browser, ...(await openWindow(browser, options)) };
}

/**
 * The windows everything has to work in: the smallest one, halves and quarters of a screen, 720p and small laptops with a
 * taskbar, up to 4K, ultrawide and upright screens.
 */
export const SIZES = [
  [640, 480], [960, 504], [960, 1008], [1280, 640], [1280, 720], [1366, 768], [1536, 864], [1920, 1080], [2560, 1080], [2560, 1440],
  [3440, 1440], [3840, 1600], [3840, 2160], [5120, 1440], [1080, 1920]
];

/** What a page leaves out where it has no room, in all pages: in the strip of the Overview the faces and the time, which its stage shows as well. */
const SPARE = '.strip :is(.when, .faces)';

/**
 * What does not fit on the screen as it is now, in words; nothing when all is well. It finds what reaches out of the window
 * or needs scrolling sideways, text that is cut off, text that lies over other text (a menu, a dialog or a message may
 * lie over the page), and text that is hard to read: in lines far longer than the measure, or centred over several, also
 * where a line is made of several boxes.
 * `oneScreen` also reports a page that has to be scrolled. What is `SPARE` is no fault as long as nothing of it is seen, and one
 * when a part is.
 */
export const misfits = (page, { oneScreen = false } = {}) => page.evaluate(([oneScreen, spare]) => {
  const found = [], area = document.querySelector('#page') ?? document.querySelector('main'); // the failed start has no page
  const say = (e) => `"${(e.ariaLabel || e.textContent || e.className || e.tagName).toString().trim().replace(/\s+/g, ' ').slice(0, 40)}"`;
  for (const box of [document.documentElement, area]) if (box.scrollWidth > box.clientWidth) found.push(`${box.id || 'the window'} scrolls sideways, ${box.scrollWidth} in ${box.clientWidth}`);
  if (oneScreen && area.scrollHeight > area.clientHeight) found.push(`the page is ${area.scrollHeight} high and has ${area.clientHeight}`);
  const texts = [], pieces = [];
  const layer = (e) => e.closest('dialog, [popover]');
  /** Whether something that is not see-through lies over `e` here: the head of a list over its rows, a menu over the page. */
  const covered = (e, x, y) => {
    const top = document.elementFromPoint(x, y);
    if (!top || top.contains(e)) return !top;
    if (layer(top) !== layer(e)) return true;
    for (let up = top; up && !up.contains(e); up = up.parentElement) if (!/^rgba\(.*, 0(\.[0-4]\d*)?\)$/.test(getComputedStyle(up).backgroundColor)) return true;
    return false;
  };
  /** Whether a box around `e` hides all of it. */
  const leftOut = (e) => {
    const { top, bottom, left, right } = e.getBoundingClientRect();
    for (let up = e.parentElement; up && up !== document.body; up = up.parentElement) {
      const edge = up.getBoundingClientRect(), { overflowX, overflowY } = getComputedStyle(up);
      if ((/hidden|clip/.test(overflowY) && (top >= edge.bottom || bottom <= edge.top)) || (/hidden|clip/.test(overflowX) && (left >= edge.right || right <= edge.left))) return true;
    }
    return false;
  };
  for (const e of document.querySelectorAll('body *')) {
    if (e.closest(spare) && leftOut(e)) continue;
    if (e.closest('.visually-hidden, [aria-hidden=true], dialog:not([open])') || !e.checkVisibility({ visibilityProperty: true })) continue;
    const text = [...e.childNodes].filter((n) => n.nodeType === 3 && n.data.trim());
    if (!text.length && !e.matches('button, input, select, img')) continue;
    const box = e.getBoundingClientRect();
    const cropped = e.matches('.icon img, .painting img'); // a portrait may be larger than its tile, to fill it, and a painting than its mask
    if (!cropped && (box.left < -1 || box.right > innerWidth + 1)) found.push(`${say(e)} reaches out of the window`);
    let top = 0, bottom = innerHeight, reachX = false, reachY = false, frame = null; // what a scrolling box hides can be scrolled to
    for (let up = e; up && up !== document.body; up = up.parentElement) {
      const { overflowX, overflowY } = getComputedStyle(up), edge = up.getBoundingClientRect();
      if (overflowY !== 'visible') { top = Math.max(top, edge.top); bottom = Math.min(bottom, edge.bottom); }
      const cutX = !reachX && /hidden|clip/.test(overflowX) && (up === e ? e.scrollWidth > e.clientWidth + 1 : box.right > edge.right + 1);
      const cutY = !reachY && /hidden|clip/.test(overflowY) && (up === e ? e.scrollHeight > e.clientHeight + 4 : box.bottom > edge.bottom + 1);
      if ((cutX || cutY) && !cropped && !e.matches('input, select')) { found.push(`${say(e)} is cut off`); break; }
      reachX ||= /auto|scroll/.test(overflowX); reachY ||= /auto|scroll/.test(overflowY);
      if (reachX || reachY) frame ??= up;
    }
    let block = e;
    while (getComputedStyle(block).display === 'inline') block = block.parentElement;
    for (const node of text) {
      const range = document.createRange();
      range.selectNodeContents(node);
      const rects = [...range.getClientRects()], wide = rects.reduce((sum, r) => sum + r.width, 0), signs = node.data.trim().replace(/\s+/g, ' ').length;
      for (const { left, right, top, bottom, width } of rects) if (width > 0) pieces.push({ block, frame, layer: layer(e), left, right, top, bottom, signs: (signs * width) / wide });
      for (const { left, right, ...whole } of rects.map((r) => r.toJSON())) {
        const r = new DOMRect(left, Math.max(top, whole.top), right - left, Math.min(bottom, whole.bottom) - Math.max(top, whole.top)); // as much of it as a scrolling box shows
        if (r.height > 0 && !covered(e, r.x + r.width / 2, r.y + r.height / 2)) texts.push({ e, r, layer: layer(e) });
      }
    }
  }
  // What one reads as a line: words side by side, whatever their size and whichever box each stands in.
  const lines = [];
  for (const piece of pieces.sort((a, b) => a.left - b.left)) {
    const high = piece.bottom - piece.top;
    const line = lines.find(({ last, right }) => last.frame === piece.frame && last.layer === piece.layer && piece.left - right > -2 && piece.left - right < high * 0.4
      && Math.min(last.bottom, piece.bottom) - Math.max(last.top, piece.top) > Math.min(high, last.bottom - last.top) * 0.5);
    if (line) Object.assign(line, { last: piece, right: piece.right, signs: line.signs + piece.signs }).blocks.add(piece.block);
    else lines.push({ last: piece, left: piece.left, right: piece.right, signs: piece.signs, blocks: new Set([piece.block]) });
  }
  // About 65 signs a line are meant; words do not break evenly, and a few narrow letters more are no fault.
  for (const { signs, blocks: [block] } of lines) if (signs > 80.5) found.push(`${say(block)} has ${Math.round(signs)} signs on a line`);
  for (const box of document.querySelectorAll('textarea')) if (box.checkVisibility() && box.value) {
    const pen = document.createElement('canvas').getContext('2d'), { font, whiteSpace, paddingLeft, paddingRight } = getComputedStyle(box);
    pen.font = font;
    const room = (box.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight)) / (pen.measureText(box.value).width / box.value.length), longest = Math.max(...box.value.split('\n').map((l) => l.length));
    const signs = Math.round(/^(pre|nowrap)$/.test(whiteSpace) ? longest : Math.min(longest, room));
    if (signs > 80) found.push(`${say(box)} has ${signs} signs on a line`);
  }
  // Centred by its own style, or by the box it stands in: then the lines share a middle, and none begins where another does.
  const spread = (all) => Math.max(...all) - Math.min(...all), of = (own) => lines.filter(({ blocks }) => [...blocks].some(own));
  for (const block of new Set(pieces.map((p) => p.block))) {
    const own = of((b) => b === block).length;
    if (own > 1 && getComputedStyle(block).textAlign === 'center' && !block.closest('button')) found.push(`${say(block)} is centred over ${own} lines`);
  }
  for (const box of new Set(pieces.map((p) => p.block.parentElement))) {
    const long = of((b) => b.parentElement === box).filter((l) => l.signs > 25); // a figure with its name below it is not a text
    if (long.length > 1 && spread(long.map((l) => l.left)) > 8 && spread(long.map((l) => (l.left + l.right) / 2)) < 4) found.push(`${say(box)} is centred over ${long.length} lines`);
  }
  texts.forEach((a, i) => texts.slice(i + 1).forEach((b) => {
    const wide = Math.min(a.r.right, b.r.right) - Math.max(a.r.left, b.r.left), high = Math.min(a.r.bottom, b.r.bottom) - Math.max(a.r.top, b.r.top);
    if (a.e !== b.e && a.layer === b.layer && wide > 2 && high > Math.min(a.r.height, b.r.height) * 0.4) found.push(`${say(a.e)} lies over ${say(b.e)}`);
  }));
  return [...new Set(found)];
}, [oneScreen, SPARE]);

/**
 * Opens the app at every one of `SIZES` at once and returns what does not fit, as lines like `640x480: "Refresh" is cut off`,
 * together with every error a window reported. An empty list is what a test wants:
 *
 *     assert.deepEqual(await atEverySize(app.url, { store: { 'wishtory.page': 'history' }, shots: 'e2e/out/history' }), []);
 *
 * Takes the options of a window, and: `query` for the mock ("?pulls=0"), `oneScreen` for a page that must not need
 * scrolling, `act(page, size)` to do something before looking, and `shots`, a path that gets "-640x480.png" added.
 */
export async function atEverySize(url, { sizes = SIZES, query = '', oneScreen, act, shots, ...options } = {}) {
  const browser = await launch();
  try {
    return (await Promise.all(sizes.map(async ([width, height]) => {
      const { page, errors } = await openWindow(browser, { still: true, ...options, width, height });
      await page.goto(`${url}/${query}`, { timeout: 90_000 });
      await page.locator('#page[aria-busy=false], main.failed').waitFor({ timeout: 90_000 });
      await page.waitForTimeout(300); // until fonts and first answers are there
      await act?.(page, [width, height]);
      if (shots) await page.screenshot({ path: `${shots}-${width}x${height}.png` });
      return [...(await misfits(page, { oneScreen })), ...errors].map((line) => `${width}x${height}: ${line}`);
    }))).flat();
  } finally { await browser.close(); }
}
