import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/features/overview/PoolTab.svelte', [["  /* Six pools need more room than four, and all of them show their faces or none does. */\n", "  /* All pools show their faces or none does, and six pools need more room than four. */\n  @container page (width < 70rem) { .faces { display: none; } }\n"]]);
edit('src/features/overview/PoolStage.svelte', [
[`  {:else if pity}<Numbers pool={pity} fours={stage.fours} lastShown={told && !stage.featured.length} title={aside && title} />
  {:else if loading}
    <div class="wait"><div class="ring"><Skeleton ring /></div><Skeleton height={1.5} width={12} /><Skeleton width={8} />{@render (aside && title)?.()}</div>
`, "  {:else if pity || loading}<Numbers pool={pity} fours={stage.fours} lastShown={told && !stage.featured.length} title={aside && title} />\n"],
["  .wait { display: grid; align-content: center; justify-items: center; gap: var(--space-3); }\n  .ring { width: min(var(--dial), 100%); margin-bottom: var(--space-4); }\n", ""],
["  import { Skeleton } from '../../lib/ui';\n", ""]]);
edit('src/features/overview/Numbers.svelte', [
["  import { Dial, Explain, Guarantee, Icon, ItemIcon, ItemPity, PullsSaved } from '../../lib/ui';", "  import { Dial, Explain, Guarantee, Icon, ItemIcon, ItemPity, PullsSaved, Skeleton } from '../../lib/ui';"],
["interface Props { pool: PoolPity; /**", "interface Props { /** null while it is loading. */ pool: PoolPity | null; /**"],
["$derived(pool.featured_odds !== null && pool.guaranteed === null);", "$derived(pool !== null && pool.featured_odds !== null && pool.guaranteed === null);"],
["const soft = $derived(softPityWords(pool)), missing = $derived(missingWords(pool)), four = $derived(fourWords(session.game, pool));", "const soft = $derived(pool && softPityWords(pool)), missing = $derived(pool && missingWords(pool)), four = $derived(pool && fourWords(session.game, pool));"],
["$derived(title ? null : library.plan(pool.pool, 1));", "$derived(title || !pool ? null : library.plan(pool.pool, 1));"],
["last = $derived(pool.recent_fives.slice(skip, skip + 5)), marks = $derived(markWords(last, pool.featured_odds));", "last = $derived(pool?.recent_fives.slice(skip, skip + 5) ?? []), marks = $derived(pool ? markWords(last, pool.featured_odds) : []);"],
[`<div class={['numbers', { gap: missing, prose: missing || unsure }]}>
  <div class="dial"><div><Dial`, `<!-- While it is loading the outline stands where the dial and its words will be. -->
<div class={['numbers', { gap: missing, prose: missing || unsure }]}>
  <div class="dial"><div>{#if !pool}<div class="ring"><Skeleton ring /></div>{:else}<Dial`],
["saved={title ? 0 : saved ?? 0} /></div></div>", "saved={title ? 0 : saved ?? 0} />{/if}</div></div>"],
["      {@render title?.()}\n      {#if pool.featured_odds", "      {@render title?.()}\n      {#if !pool}<Skeleton height={1.5} width={12} /><Skeleton width={8} />{:else}\n      {#if pool.featured_odds"],
["onclick={() => session.openPage('transfer')}>Import a file</button></p>{/if}\n    </div>\n    {#if !title}\n", "onclick={() => session.openPage('transfer')}>Import a file</button></p>{/if}\n      {/if}\n    </div>\n    {#if !title && !pool}<div class=\"saved\"></div><div class=\"last\"></div><div class=\"fours\"></div>\n    {:else if !title && pool}\n"],
["      {#if four || fours.length}\n        <div class=\"fours\">\n          {#if four}<span class=\"small\">{four}</span>{/if}\n          {#if fours.length}<span class=\"row\">{#each fours as id (id)}<ItemIcon {id} name={nameOf(id, 4)} rank={4} size={2} alone />{/each}</span>{/if}\n        </div>\n      {/if}\n", "      <div class=\"fours\">\n        {#if four}<span class=\"small\">{four}</span>{/if}\n        {#if fours.length}<span class=\"row\">{#each fours as id (id)}<ItemIcon {id} name={nameOf(id, 4)} rank={4} size={2} alone />{/each}</span>{/if}\n      </div>\n"],
]);
