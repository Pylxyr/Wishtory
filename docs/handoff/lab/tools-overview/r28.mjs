import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/Art.svelte', [
["   * melts only where the room ends, along a curve, so that no straight edge shows. On a light scene a long melt of dark paint\n   * is a grey smudge: there it is short.\n",
 "   * melts only where the room ends, along a curve, so that no straight edge shows. On a light scene a long melt of dark paint\n   * is a grey smudge: there it is short. \`scripts/draw-melts.mjs\` draws these curves, and says why they are pictures.\n"],
["    mask-image: radial-gradient(ellipse 50% 78%, #000 74%, transparent 100%);\n", "    mask: url('./melt/dark.png?inline') 0 0 / 100% 100%;\n"],
[".painting { mask-image: radial-gradient(ellipse 50% 74%, #000 88%, transparent 100%); }", ".painting { mask-image: url('./melt/light.png?inline'); }"],
["{ mask-image: radial-gradient(ellipse 62% 100% at 50% 0, #000 89%, transparent 99.5%); }", "{ mask: url('./melt/ground.png?inline') 0 0 / 100% 100%; }"]]);
