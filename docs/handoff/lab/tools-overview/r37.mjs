import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
let art = readFileSync('src/lib/ui/Art.svelte', 'utf8');
art = art.slice(art.indexOf('<script lang="ts">\n'));
writeFileSync('src/lib/ui/Art.svelte', art);
edit('src/lib/ui/Art.svelte', [
["  import ArtEmblem from './ArtEmblem.svelte';", "  import { keep } from './ahead';\n  import ArtEmblem from './ArtEmblem.svelte';"],
["const PATIENCE = 800;", "const PATIENCE = 400;"]]);
edit('src/lib/ui/halftone.ts', [
["/** The colours of a picture, one for every dot of its print; null when they cannot be read. */\nexport async function sample(src: string, across = ACROSS): Promise<Uint8ClampedArray | null> {\n",
`const known = new Map<string, Promise<Uint8ClampedArray | null>>();
/** The colours of a picture, one for every dot of its print; null when they cannot be read. Each is read once. */
export function sample(src: string): Promise<Uint8ClampedArray | null> {
  const found = known.get(src) ?? read(src, ACROSS);
  known.set(src, found);
  void found.then((pixels) => pixels ?? known.delete(src));
  return found;
}

async function read(src: string, across: number): Promise<Uint8ClampedArray | null> {
`]]);
edit('src/lib/ui/index.ts', [["export { default as Art } from './Art.svelte';\n", "export { fetchAhead } from './ahead';\nexport { default as Art } from './Art.svelte';\n"]]);
edit('src/features/overview/Overview.svelte', [
["  import { Tabs } from '../../lib/ui';", "  import { fetchAhead, Tabs } from '../../lib/ui';"],
["  $effect(() => (onStage === null ? undefined : scenery.stage(onStage.split(' ').filter(Boolean))));\n",
`  $effect(() => (onStage === null ? undefined : scenery.stage(onStage.split(' ').filter(Boolean))));

  /** Everybody the pools of this game can show, those on the stage first: nobody then waits for a picture when the pool changes.
   *  Text, so that a banner's minutes going by do not begin it again. */
  const everybody = $derived(told && !loading ? [chosen, ...tabs.keys()].map((i) => {
    const { stage: { featured }, pity } = tabs[i], fives = pity?.recent_fives.map((five) => five.item_id) ?? [];
    const large = featured.length ? featured.map(({ id }) => id) : fives.slice(0, 1);
    return [large, [...fives.slice(0, 6), ...pity?.recent_fours.map((four) => four.item_id) ?? []]].map((ids) => ids.join(' ')).join('|');
  }).join('/') : '');
  $effect(() => {
    const ids = everybody.split('/').map((pool) => pool.split('|').map((list) => list.split(' ').filter(Boolean)));
    return fetchAhead([0, 1].flatMap((small) => ids.flatMap((pool) => (pool[small] ?? []).map((id) => ({ item: catalog.itemById(id), large: !small })))));
  });
`]]);
