import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/features/overview/Figures.svelte', [
["<script lang=\"ts\">\n", "<script lang=\"ts\" module>\n  /** The room that the names of each stage had last, in rem. The page is built anew for every game: to measure first and set the\n   * names after that would lay it out twice, in the one frame there is for it. */\n  const roomsBefore = new Map<string, { height: number; rooms: number[] }>();\n</script>\n\n<script lang=\"ts\">\n"],
["  import type { FiveStar }", "  import { untrack } from 'svelte';\n  import type { FiveStar }"],
["  let height = $state(Infinity), rooms = $state<number[]>([]);\n", `  const where = $derived(\`\${session.game}|\${stage.pool}|\${level}\`), last_ = 0;
  let { height, rooms } = $state(untrack(() => roomsBefore.get(where)) ?? { height: Infinity, rooms: [] });
  $effect(() => { roomsBefore.set(where, { height, rooms: [...rooms] }); });
`]]);
