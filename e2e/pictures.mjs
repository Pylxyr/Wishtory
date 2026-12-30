// The pictures in the windows of the checks. On a PC they are the real ones: fetched once, from the hosts and folders the app itself
// uses, and from the disk afterwards. E2E_PICTURES names a folder that several checkouts can share, otherwise it is e2e/out/pictures.
// They belong to HoYoverse and are never committed. On GitHub, where CI is set, all are drawn here and none is fetched. A check can
// ask for drawn ones too, and one stands in for a real one that cannot be fetched.
import { randomUUID } from 'node:crypto';
import { mkdir, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { crc32, deflateSync } from 'node:zlib';

/** What a window shows when its check asks for nothing else. */
export const USUAL = process.env.CI ? 'drawn' : 'real';

const FOLDER = resolve(process.env.E2E_PICTURES || fileURLToPath(new URL('out/pictures', import.meta.url)));
/** As in `crates/wishtory-core/src/art.rs`, which decides what the app may load. */
const SOURCES = [
  'enka.network/ui/', 'raw.githubusercontent.com/MadeBaruna/paimon-moe/main/static/images/',
  'act-webstatic.hoyoverse.com/event-static-hoyowiki-admin/', 'act-upload.hoyoverse.com/event-ugc-hoyowiki/'
];
/** The two things that may be asked of the wiki, each with the name its answer is kept under. */
const ASKED = [['?x-oss-process=image/resize,w_1024', /\.(png|webp|jpg)$/, '-small.$1'], ['?x-oss-process=image/format,png', /\.gif$/, '-still.png']];
const LARGEST = 8 * 1024 * 1024, AT_ONCE = 6;

/** The address of the file, what its name has to end in, and the name it is kept under: a "?" cannot be part of one on Windows. */
function parts(address) {
  const asked = address.includes('.hoyoverse.com/') && ASKED.find(([query]) => address.endsWith(query));
  if (!asked) return { file: address, ending: /\.(png|webp|jpg)$/, kept: address };
  const [query, ending, name] = asked, file = address.slice(0, -query.length);
  return { file, ending, kept: file.replace(ending, name) };
}
function allowed(address) {
  const { file, ending } = parts(address);
  return address.length <= 300 && SOURCES.some((source) => address.startsWith(source))
    && /^[\w./-]+$/.test(file) && ending.test(file) && file.split('/').every((part) => part && !part.startsWith('.'));
}
const fileOf = (address) => join(FOLDER, parts(address).kept);

/** The kind of picture, by its first bytes; null when it is none. */
function kind(bytes) {
  const start = bytes.toString('latin1', 0, 12);
  return start.startsWith('\x89PNG\r\n\x1a\n') ? 'image/png' : start.startsWith('\xff\xd8\xff') ? 'image/jpeg' : /^RIFF.{4}WEBP$/s.test(start) ? 'image/webp' : null;
}

/** An ellipse on nothing, in a colour of its own, with the proportions of the real files. */
const SHAPES = [
  [/UI_Gacha_AvatarImg_/, 512, 256], [/AvatarDrawCard/, 512, 512], [/IconRole\d/, 270, 476], [/characters\/full/, 512, 256],
  [/UI_Gacha_EquipIcon_/, 128, 256], [/LightConeMaxFigures/, 226, 315], [/zzz\/Weapon_/, 156, 156], [/hoyowiki/, 400, 400], [/./, 64, 64]
];
const drawn = new Map();
export function draw(url) {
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

let free = AT_ONCE;
const line = [];
async function inTurn(work) {
  if (free) free--; else await new Promise((go) => line.push(go));
  try { return await work(); } finally { const next = line.shift(); if (next) next(); else free++; }
}

/** The picture from its host, kept on the disk; null when the host says that it has none. Throws when there is no answer to go by. */
async function fetched(address, file) {
  const answer = await fetch(`https://${address}`, { redirect: 'error', signal: AbortSignal.timeout(20_000) });
  if (answer.status === 404) return null;
  if (!answer.ok) throw new Error(`HTTP ${answer.status}`);
  const bytes = Buffer.from(await answer.arrayBuffer());
  if (!kind(bytes) || bytes.length > LARGEST) throw new Error('the answer is no picture');
  // Under another name until it is whole: another run may look for it at this moment.
  const part = `${file}.${randomUUID()}.part`;
  try {
    await mkdir(dirname(file), { recursive: true });
    await writeFile(part, bytes);
    await rename(part, file);
  } catch (e) {
    await rm(part, { force: true });
    if (!await readFile(file).catch(() => null)) throw e; // else another run was faster
  }
  return bytes;
}

/** Hosts that did not answer in this run, with the reason. They are not asked again. */
const silent = new Map(), standIns = new Set();
/** How often a browser broke off a picture, by its reason. Then a check about pictures can fail with nothing wrong in the page. */
const lost = new Map();
export const losing = (why) => { lost.set(why, (lost.get(why) ?? 0) + 1); };
process.on('exit', () => {
  if (lost.size) console.log(`LOST PICTURES: ${[...lost].map(([why, times]) => `${times} times ${why}`).join(', ')}`);
  if (standIns.size) console.log(`DRAWN STAND-INS for ${standIns.size} real pictures: ${[...silent].map(([host, why]) => `${host} (${why})`).join(', ')}`);
});

async function find(address) {
  const file = fileOf(address), host = address.split('/')[0];
  const kept = await readFile(file).catch(() => null);
  if (kept && kind(kept)) return kept;
  return inTurn(async () => {
    if (!silent.has(host)) try { return await fetched(address, file); } catch (e) { silent.set(host, e.cause?.code ?? e.message); }
    standIns.add(address);
    return draw(address);
  });
}

const asked = new Map();
/** Each is looked for once in a run, whoever asks. */
function real(address) {
  if (!asked.has(address)) asked.set(address, find(address));
  return asked.get(address);
}

let base;
/**
 * Where a window finds the real pictures. It answers as the app does behind its `art` scheme (`src-tauri/src/art.rs`), under
 * `<base><host>/<path>`, so that the browser keeps what it has. Through the test driver it would load every picture anew each time.
 */
export const pictureBase = () => base ??= new Promise((ready, fail) => {
  const server = createServer(async (request, response) => {
    const address = request.url.slice(1), fine = allowed(address), bytes = fine ? await real(address) : null;
    response.writeHead(bytes ? 200 : fine ? 404 : 403, {
      'content-type': bytes ? kind(bytes) : 'text/plain', 'cache-control': bytes ? 'public, max-age=31536000, immutable' : 'no-store', 'access-control-allow-origin': '*'
    }).end(bytes ?? undefined);
  });
  server.on('error', fail);
  server.on('connection', (socket) => socket.unref());
  server.listen(0, '127.0.0.1', () => ready(`http://127.0.0.1:${server.address().port}/`));
  server.unref(); // a script that is done ends without closing it
});
