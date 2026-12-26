import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/features/overview/words.ts', [
["import type { GameId, PoolPity, PullPlan }", "import type { FiveStar, GameId, PoolPity, PullPlan }"],
["import { FOUR_STAR_PITY, inSoftPity } from '../../lib/domain/pity';\n", "import { outcomeWords, type OutcomeWords } from '../../lib/domain/outcome';\nimport { FOUR_STAR_PITY, inSoftPity } from '../../lib/domain/pity';\n"],
["/** Why a counter is only a minimum", `const MARKS: OutcomeWords['mark'][] = ['check', 'close', 'dot', 'unknown'];

/** What the marks under these 5★ mean, "won 50/50", "lost", "guaranteed": only those that are there, and the odds once. */
export function markWords(fives: readonly Pick<FiveStar, 'outcome' | 'pity'>[], odds: number | null): OutcomeWords[] {
  const marked = fives.filter((five) => five.pity !== null).map((five) => outcomeWords(five.outcome, odds));
  const there = MARKS.flatMap((mark) => marked.find((words) => words?.mark === mark) ?? []);
  const won = there.some(({ mark }) => mark === 'check');
  return there.map((words) => ({ ...words, text: won && words.mark === 'close' ? 'lost' : words.text.toLowerCase() }));
}

/** Why a counter is only a minimum`]]);
edit('src/features/overview/Numbers.svelte', [
["import { Dial, Explain, Guarantee, ItemIcon,", "import { Dial, Explain, Guarantee, Icon, ItemIcon,"],
["import { chanceWords, fourWords, missingWords,", "import { chanceWords, fourWords, markWords, missingWords,"],
["last = $derived(pool.recent_fives.slice(skip, skip + 5));\n", "last = $derived(pool.recent_fives.slice(skip, skip + 5)), marks = $derived(markWords(last, pool.featured_odds));\n"],
["          <p class=\"note\">{lastShown ? 'The ones before it' : `The pulls your last ${star} took`}, newest first</p>\n", `          <p class="note">{lastShown ? 'The ones before it' : 'Pulls each one took'}{#if marks.length}<!--
            -->:{#each marks as { mark, tone, text }, i (mark)}{i ? ', ' : ' '}<span class="mark"><span class={tone}><Icon name={mark} size={0.75} /></span> {text}</span>{/each}{:else}, newest first{/if}</p>
`],
["  .row { display: flex; justify-content: center;", "  .mark { white-space: nowrap; }\n  .mark :global(svg) { vertical-align: -0.125em; }\n  .row { display: flex; justify-content: center;"]]);
