import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replaceAll(a, () => b); } writeFileSync(f, c); };
edit('src/features/overview/Numbers.svelte', [
["    {#if !title && !pool}<div class=\"saved\"></div><div class=\"last\"></div><div class=\"fours\"></div>\n    {:else if !title && pool}\n", "    {#if !title}\n"],
["      {#if last.length}\n        <div class=\"last\">", "      {#if pool && last.length}\n        <div class=\"last\">"],
["      {:else if !pool.five_stars}<p class=\"last muted small\">No {star} from here is saved yet.</p>{/if}", "      {:else}<p class=\"last muted small\">{pool && !pool.five_stars ? `No ${star} from here is saved yet.` : ''}</p>{/if}"],
["'Pulls each one took'", "'Pulls each took'"],
["<div class={['numbers', { gap: missing, prose: missing || unsure }]}>", "<div class={['numbers', { aside: title, gap: missing, prose: missing || unsure }]}>"],
["  .numbers { display: grid;", "  /* Every pool has the room that most of them need, so the dial and the field stay where they are when another one comes. */\n  .numbers { --headline: var(--size-h2); --soft: 1rem; --last: 5.15rem; display: grid;"],
["  .says { display: grid; justify-items: center; gap: var(--space-1); }\n", "  .says { display: grid; align-content: center; justify-items: center; gap: var(--space-1); min-height: calc(1.25 * var(--headline) + var(--space-1) + 1.5 * var(--soft)); }\n  .aside .says { min-height: 0; }\n"],
["  .headline { font-size: var(--size-h2); line-height: 1.25; }", "  .headline { font-size: var(--headline); line-height: 1.25; }\n  .soft { font-size: var(--soft); }"],
["  .last { display: grid; justify-items: center; gap: var(--space-1); }", "  .last { display: grid; align-content: start; justify-items: center; gap: var(--space-1); min-height: var(--last); }"],
["  .fours { display: flex;", "  .fours { min-height: 2rem; display: flex;"],
["  @container stage (height < 35rem) {\n    .numbers, .words { gap: var(--space-2); }\n    .headline { font-size: var(--size-h3); }\n    .soft { font-size: var(--size-small); }\n", "  @container stage (width < 68.5rem) { .numbers { --last: 6.2rem; } } /* the marks need a line of their own there */\n  @container stage (height < 35rem) {\n    .numbers { --headline: var(--size-h3); --soft: var(--size-small); --last: 3.85rem; }\n    .numbers, .words { gap: var(--space-2); }\n"],
["    .numbers { grid-template: auto / minmax(0, var(--dial)) auto; justify-content: center; align-items: center; gap: var(--space-6); height: auto; }\n", "    .numbers { grid-template: auto / minmax(0, var(--dial)) minmax(0, 20.5rem); justify-content: center; align-items: center; gap: var(--space-6); height: auto; --last: 5.15rem; }\n    .numbers.aside { grid-template-columns: minmax(0, var(--dial)) auto; }\n"]]);
edit('e2e/overview.mjs', [["Pulls each one took", "Pulls each took"]]);
