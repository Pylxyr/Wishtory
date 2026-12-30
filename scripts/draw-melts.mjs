// Draws src/lib/ui/melt/*.png: how the edges of a painting melt into the backdrop (`Art.svelte`).
//
//   node scripts/draw-melts.mjs
//
// They are pictures and not gradients in CSS because of the graphics card: for a gradient as a mask it has to build a shader first,
// and the first painting on the stage would stop everything else for about 150 ms. For a picture that shader is always there.
import { writeFileSync } from 'node:fs';
import { crc32, deflateSync } from 'node:zlib';

const SIZE = 256;
/**
 * An ellipse around `middle`, `radius` wide and high, all as shares of the picture: solid up to `from` of its radius, gone at `to`.
 * And `sides`: how much of the width melts at the left and at the right.
 */
const MELTS = {
  // Where the room ends a painting melts along a curve, so that no straight edge shows.
  dark: { middle: [0.5, 0.5], radius: [0.5, 0.78], from: 0.74, to: 1 },
  // On a light scene a long melt of dark paint is a grey smudge, so it is short.
  light: { middle: [0.5, 0.5], radius: [0.5, 0.74], from: 0.88, to: 1 },
  // Genshin's files are cut off flat below the ground the figure stands on.
  ground: { middle: [0.5, 0], radius: [0.62, 1], from: 0.89, to: 0.995 },
  // The same where the whole painting is shown: nearly flat, so that nothing is lost of what lies beside the figure. The sides of
  // some files are cut too, through petals and flowers.
  edges: { middle: [0.5, 0], radius: [1.25, 1], from: 0.91, to: 0.995, sides: 0.025 },
  sides: { sides: 0.02 }
};

function png(alpha) {
  const rows = Buffer.alloc((SIZE * 2 + 1) * SIZE); // grey and alpha, and one byte before every row
  for (let y = 0; y < SIZE; y++) for (let x = 0; x < SIZE; x++) rows[y * (SIZE * 2 + 1) + 2 + x * 2] = Math.round(255 * alpha((x + 0.5) / SIZE, (y + 0.5) / SIZE));
  const part = (name, data) => {
    const named = Buffer.concat([Buffer.from(name), data]), out = Buffer.alloc(named.length + 8);
    out.writeUInt32BE(data.length); named.copy(out, 4); out.writeUInt32BE(crc32(named), named.length + 4);
    return out;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(SIZE); head.writeUInt32BE(SIZE, 4); head.set([8, 4], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part('IHDR', head), part('IDAT', deflateSync(rows, { level: 9 })), part('IEND', Buffer.alloc(0))]);
}

const share = (value) => Math.min(1, Math.max(0, value));
for (const [name, { middle: [mx, my] = [0.5, 0.5], radius: [rx, ry] = [Infinity, Infinity], from = 0, to = 1, sides = 0 }] of Object.entries(MELTS)) {
  const file = png((x, y) => share((to - Math.hypot((x - mx) / rx, (y - my) / ry)) / (to - from)) * (sides ? share(Math.min(x, 1 - x) / sides) : 1));
  writeFileSync(new URL(`../src/lib/ui/melt/${name}.png`, import.meta.url), file);
  console.log(`${name}.png: ${file.length} bytes`);
}
