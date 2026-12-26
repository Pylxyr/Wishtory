import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
// ---- strip
let t = readFileSync('src/features/overview/PoolTab.svelte', 'utf8');
t = t.slice(0, t.indexOf('{#if pity}<MiniDial')) + `<span class={['pool', { fixed: alwaysOpen(stage.pool) }]}>
  <span class="known">
    {#if pity}<MiniDial {...counterOf(pity)} hard={pity.hard_pity} soft={pity.soft_pity} />
    {:else if loading}<span class="dial"><Skeleton height="100%" /></span>{/if}
    <span class="words">
      <b>{shortPool(label)}</b>
      <span class="facts">
        {#if words}<span class={words.tone || 'plain'}>{words.short}</span>{/if}
        {#if when}<span class="when">{when}</span>{/if}
      </span>
    </span>
  </span>
  {#if stage.featured.length}
    <span class="faces">
      {#each stage.featured as { id } (id)}<ItemIcon {id} name={nameOf(id)} rank={5} size={2} alone />{/each}
    </span>
  {/if}
</span>

<style>
  /* A tab is as wide as its place in the strip, whatever comes to stand in it (see \`.strip\` in \`Overview\`): nobody clicks on a tab
     that moves away. What finds no room goes to a second line, and that one is not shown: the faces first, which stand on the stage
     as well, then the time where something else tells how it is with the pool. Nothing is ever shown in part. */
  .pool { display: flex; flex: 1; flex-wrap: wrap; align-items: center; gap: 1rem var(--tab-inner, var(--space-3)); min-width: 0; height: max(var(--size, 3rem), 2.625rem); overflow: clip; }
  .known { display: flex; align-items: center; gap: inherit; height: 100%; }
  .dial { flex: none; width: var(--size, 3rem); height: var(--size, 3rem); border-radius: 50%; overflow: hidden; }
  .words { display: grid; gap: 0.125rem; color: var(--text); line-height: 1.25; }
  .facts { display: flex; flex-wrap: wrap; gap: 1rem var(--space-3); height: 1.25em; overflow: clip; font-size: var(--size-small); }
  .gold { font-weight: 600; }
  .when { color: var(--muted); }
  .faces { display: flex; gap: var(--space-1); }
  @container page (width < 44rem) { b { font-size: var(--size-small); } }
</style>
`;
writeFileSync('src/features/overview/PoolTab.svelte', t);
edit('src/features/overview/Overview.svelte', [
["  /* Closer together where the window is narrow,", `  /* The pools share the strip evenly, before anything is known of them but their names. One that is always open has neither a
     rate-up nor a time, so it takes no more than it needs. */
  .strip :global([role=tab]) { flex: 1 1 0; min-width: min-content; max-width: 27rem; }
  .strip :global([role=tab]:has(.fixed)) { flex: none; }
  /* Closer together where the window is narrow,`]]);
