import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
const O = 'src/features/overview/';
edit(O + 'Overview.svelte', [
["<script lang=\"ts\">\n", "<script lang=\"ts\" module>\n  /** The room of the stages as it was last, in rem. The page is built anew for every game, and its window is the same one. */\n  let roomBefore = { width: 0, height: 0 };\n</script>\n\n<script lang=\"ts\">\n"],
["import { catalog, library, prefs, rem, scenery, session } from", "import { catalog, library, prefs, scenery, session } from"],
["  import PoolTab from './PoolTab.svelte';\n", "  import PoolTab from './PoolTab.svelte';\n  import { sized } from './sized';\n"],
["  let clientWidth = $state(0), clientHeight = $state(0);\n", ""],
["  /** The room of the stages, in rem. Where it is much higher than wide they stand under each other. */\n  const room = $derived({ width: clientWidth / rem.px, height: clientHeight / rem.px });\n",
 "  /** The room of the stages, in rem. Where it is much higher than wide they stand under each other. */\n  let room = $state.raw(roomBefore);\n"],
["<div class=\"room\" bind:clientWidth bind:clientHeight>", "<div class=\"room\" {@attach sized((width, height) => { room = roomBefore = { width, height }; })}>"]]);
edit(O + 'Figures.svelte', [
["import { catalog, clock, rem, session } from", "import { catalog, clock, session } from"],
["  import { nameOf } from './names';\n", "  import { nameOf } from './names';\n  import { sized } from './sized';\n"],
["  /** The names are as large as the narrowest place allows, or as the height does. */\n  let height = $state(0), rooms = $state<number[]>([]);\n",
 "  /** The names are as large as the narrowest place allows, or as the height does; all in rem. */\n  let height = $state(Infinity), rooms = $state<number[]>([]);\n"],
["faces.map((_, i) => (rooms[i] || Infinity) / rem.px), height && height < 24 * rem.px ? 'h3' : 'h2'", "faces.map((_, i) => rooms[i] || Infinity), height < 24 ? 'h3' : 'h2'"],
[" bind:clientHeight={height}\n", " {@attach sized((_, high) => { height = high; })}\n"],
[" bind:clientWidth={rooms[i]} style:--line", " {@attach sized((width) => { rooms[i] = width; })} style:--line"]]);
let c = readFileSync('src/lib/ui/ArtPrint.svelte', 'utf8'); console.log(c.includes('bind:clientWidth'));
