<script lang="ts">
  // What did I get, when, and did I win it. A ledger by day, the pools beside it and, where there is room, the months.
  import { untrack } from 'svelte';
  import type { PoolKey } from '../../lib/backend/types.gen';
  import { counterOf } from '../../lib/domain/dial';
  import { groupDigits, plural } from '../../lib/domain/format';
  import { indexHistory, layOut, ROW, type HistoryChoice } from '../../lib/domain/history';
  import { shortPool } from '../../lib/domain/games';
  import { lastUpTo } from '../../lib/domain/rising';
  import { dateLabel } from '../../lib/domain/time';
  import { library, prefs, rem, session, toasts } from '../../lib/state';
  import { Button, Choice, EmptyState, IconButton, NoPulls, Panel, Ranked, SelectField, Skeleton, TextField, VirtualList } from '../../lib/ui';
  import { copyText, historyCsv } from './csv';
  import GapRow from './GapRow.svelte';
  import Months from './Months.svelte';
  import { sameRow, type Listed } from './place';
  import Pools from './Pools.svelte';
  import PullRow from './PullRow.svelte';
  import { holeWords, narrowed, nothingWords, sinceWords, summaryWords } from './words';

  const filter = session.historyFilter, { r5, r4 } = session.info;

  const pools = $derived(library.pity ?? []);
  const index = $derived(library.history && indexHistory(library.history, pools));
  /** The Beginners' Wish and the Departure Warp have pulls to look back at, and no counter. */
  const uncounted = $derived(index?.uncounted.map((p) => ({ ...p, label: `${p.label} ${session.info.wish}` })) ?? []);
  const chosen = $derived(pools.find((p) => p.pool === filter.pool));
  const chosenPool = $derived(chosen ?? uncounted.find((p) => p.pool === filter.pool));
  const choice = $derived<HistoryChoice>({ ranks: prefs.historyRank, tossed: filter.tossed, pool: chosenPool?.pool ?? null, query: filter.query });
  const layout = $derived(index && layOut(index, choice));
  const total = $derived(index ? index.table.id.length - index.doubtful.size : session.account?.pull_count ?? 0);

  type Show = HistoryChoice['ranks'] | 'tossed';
  const SHOW: { id: Show; label: string }[] = [{ id: 'all', label: 'All' }, { id: 'four', label: `${r4} and up` }, { id: 'five', label: r5 }, { id: 'tossed', label: 'Won or lost' }];
  const show = $derived<Show>(filter.tossed ? 'tossed' : prefs.historyRank);
  function showOnly(id: Show) {
    filter.tossed = id === 'tossed';
    if (id !== 'tossed') prefs.historyRank = id;
    toTop();
  }
  function choosePool(pool: PoolKey | null) { filter.pool = pool; toTop(); }
  /** The pool's name in a select, which has little room in a small window. */
  const brief = (label: string) => shortPool(label).replace('Collaboration', 'Collab');
  function clear() { Object.assign(filter, { pool: null, query: '', tossed: false }); }

  let width = $state(0), listWidth = $state(0);
  const roomy = $derived(width / rem.px >= 98), tight = $derived(listWidth / rem.px < 48);
  /**
   * The height of every row, in rem. The first one of a day is never lower than the date beside it, and in the narrow list a
   * long name gets a second line. It is asked for every row at every key, so it holds what it needs itself.
   */
  const height = $derived.by(() => {
    if (!index || !layout) return 2.75;
    const { kinds, refs, opens } = layout, { item, items } = index.table, { doubtful } = index;
    const width = listWidth / rem.px;
    // What the column of names has. A letter of the text is 0.55 rem at most on average, one of a display face 0.62.
    const names = tight ? width - 16.5 : width - 27.5 - Math.max(8, (width - 27.5) / 3);
    const long = items.map((i) => i.name.length * (i.rank === 5 ? 0.62 : 0.55) > names);
    const five = tight ? (width < 30 ? 6.25 : 4.5) : 4.75, line = tight ? 4.75 : 3.25;
    return (r: number): number => {
      const kind = kinds[r];
      if (kind === ROW.question) return width < 30 ? 7.5 : width < 56 ? 5.25 : line;
      if (kind < ROW.three) return line;
      const unsure = !items[item[refs[r]]].rank_is_known || doubtful.has(refs[r]);
      // Why it is not counted takes two lines in the wide list, and that is all such a row holds, whatever its rank.
      if (unsure && !tight) return line;
      if (kind === ROW.five) return five + (long[item[refs[r]]] ? 1.5 : 0);
      if (long[item[refs[r]]]) return tight ? 4.5 : 3.75;
      if (tight && (width < 30 || unsure)) return 4;
      return kind === ROW.three && opens[r] === 0 ? 2.25 : 2.75;
    };
  });

  let list = $state<VirtualList>();
  let top = $state(0);
  const toTop = () => list?.scrollToRow(0);
  const monthRows = $derived(layout?.months.map((m) => m.row) ?? []);

  // A refresh puts new pulls above. Whoever reads further down keeps the pull that is first in view where it is; at the very top
  // nothing is held, and the new ones show. Another choice is another list, which starts at its top.
  let before: (Listed & { choice: HistoryChoice }) | null = null;
  let held: { row: number; offset: number } | null = null;
  /** The question whose button has the focus. New rows can give it another one, which draws it anew. */
  let asked: Element | null = null;
  const sameChoice = (a: HistoryChoice, b: HistoryChoice) => a.ranks === b.ranks && a.tossed === b.tossed && a.pool === b.pool && a.query === b.query;
  $effect.pre(() => {
    const now = index && layout ? { index, layout, choice } : null;
    untrack(() => {
      asked = document.activeElement?.closest('.list .question') ?? null;
      const last = before;
      if (!now) return;
      before = now;
      if (!last || last.layout === now.layout || !list || !sameChoice(last.choice, now.choice) || list.offsetOf(0) > -0.1) return;
      const from = last.layout.kinds.findIndex((kind, r) => r >= top && kind >= ROW.three);
      const row = from < 0 ? null : sameRow(last, now, from);
      if (row !== null) held = { row, offset: list.offsetOf(from) };
    });
  });
  $effect(() => { // when the new rows are in the page, and before they are painted
    void layout;
    if (held) list?.bringRow(held.row, held.offset);
    held = null;
    if (asked && !asked.isConnected && document.activeElement === document.body) list?.focus();
  });

  async function copy() {
    if (!index || !layout) return;
    const pulls = layout.listed;
    try {
      await copyText(historyCsv(index.table, layout));
      toasts.ok(`${plural(pulls, layout.listed === layout.shown ? 'pull' : 'row')} copied as CSV.`);
    } catch {
      toasts.error({ code: 'file', message: 'The pulls could not be copied. Try again.' });
    }
  }
</script>

{#snippet date(day: number)}
  <b>{dateLabel(index!.days[day])}</b> <span class="muted">{plural(layout!.dayTotals[day], 'pull')}</span>
{/snippet}

<h2 class="visually-hidden">History</h2>
{#if !session.account || (index ? !index.table.id.length : total === 0 && !library.error)}
  <NoPulls>Every pull will be listed here by day, with the pulls each {r5} took and whether you won it.</NoPulls>
{:else}
  <div class={['history', { roomy }]} bind:clientWidth={width}>
    <div class="pools"><Pools {pools} {uncounted} {total} bind:value={() => choice.pool, choosePool} /></div>

    <div class="tools">
      <TextField class="search" label="Name or banner" type="search" bind:value={() => filter.query, (query) => { filter.query = query; toTop(); }} />
      <div class="pool"><SelectField label="Pool" options={[{ value: '', label: 'All pools' }, ...[...pools, ...uncounted].map((p) => ({ value: p.pool as string, label: brief(p.label) }))]}
        bind:value={() => choice.pool ?? '', (id) => choosePool((id || null) as PoolKey | null)} /></div>
      <div class="show-wide"><Choice label="Show" options={SHOW} bind:value={() => show, showOnly} /></div>
      <div class="show-narrow"><SelectField label="Show" options={SHOW.map(({ id, label }) => ({ value: id, label }))} bind:value={() => show, showOnly} /></div>
      <div class="count muted small">
        {#if chosen?.total}
          {const five = $derived(sinceWords(r5, counterOf(chosen), chosen.five_stars > 0))}
          {const four = $derived(sinceWords(r4, counterOf({ pity: chosen.four_pity, at_least: chosen.four_at_least, total: chosen.total }), chosen.four_stars > 0))}
          <span class="counters"><Ranked text={`${five}, ${four}`} /></span>
        {/if}
        <span role="status">{#if layout}{groupDigits(layout.shown)} of {plural(layout.saved, 'pull')}{/if}</span>
        <IconButton icon="copy" label="Copy these pulls as CSV" disabled={!layout?.listed} onclick={copy} />
      </div>
    </div>

    <div class={['list', { tight }]} bind:clientWidth={listWidth}>
      {#if index && layout?.listed}
        <Panel flush class="frame">
          <VirtualList label="Pulls" count={layout.kinds.length} {height} groups={layout.dayRows} remember="history|{session.view}" takesFocus bind:top bind:this={list}>
            {#snippet header()}
              <div class={['head', 'small', { tight }]} aria-hidden="true">
                <span class="day">Day</span><span class="name">Name</span><span class="took">Pulls it took</span>{#if !tight}<span>Pool</span><span class="time">Time</span>{/if}
              </div>
            {/snippet}
            {#snippet group(g)}<div class={['date', { tight }]}>{@render date(layout.dayRefs[g])}</div>{/snippet}
            {#snippet row(r)}
              {const kind = $derived(layout.kinds[r])}
              <div class={['row', { first: r === 0, 'new-day': layout.opens[r], tight }]}>
                {#if layout.opens[r]}<h3 class="visually-hidden">{@render date(layout.dayRefs[lastUpTo(layout.dayRows, r)])}</h3>{/if}
                {#if kind === ROW.question}
                  {const gap = $derived(index.questions[layout.refs[r]].gap)}
                  {#key gap.from + '|' + gap.to}<GapRow {gap} />{/key}
                {:else if kind === ROW.hole}
                  {const hole = $derived(index.table.holes[layout.refs[r]])}
                  <p class={['missing', { answered: hole.rests_on_an_answer }]}>{holeWords(hole)}</p>
                {:else if kind === ROW.start}<p class="missing">Your saved pulls begin here. Earlier pulls may be missing.</p>
                {:else}<PullRow {index} i={layout.refs[r]} {pools} {tight} />{/if}
              </div>
            {/snippet}
          </VirtualList>
        </Panel>
      {:else if index && layout}
        {const hidden = $derived(choice.tossed ? 0 : layout.matching)}
        {const { title, why } = $derived(nothingWords(session.info, choice, chosenPool?.label, hidden))}
        <Panel flush class="frame nothing">
          <EmptyState {title}>{why}
            {#snippet actions()}
              {#if hidden}<Button kind="primary" onclick={() => showOnly('all')}>Show every rank</Button>{/if}
              {#if narrowed(choice)}<Button kind={hidden ? undefined : 'primary'} onclick={clear}>Clear filters</Button>{/if}
            {/snippet}
          </EmptyState>
        </Panel>
      {:else if !library.error}
        <div class="loading">{#each Array(10) as _, i (i)}<Skeleton height={2.75} />{/each}</div>
      {/if}
    </div>

    {#if roomy && index && layout?.listed}
      {const { title, lines } = $derived(summaryWords(r5, layout.summary, layout.matching))}
      <aside class="months" aria-label="Filtered history">
        <div class="summary">
          <h3><Ranked text={title} /></h3>
          {#each lines as line (line)}<p>{line}</p>{/each}
        </div>
        <Months {index} months={layout.months} here={lastUpTo(monthRows, top)} onopen={(month) => list?.scrollToRow(month.row)} />
      </aside>
    {/if}
  </div>
{/if}

<style>
  .history { --date: 7.5rem; height: 100%; display: grid; grid-template: "tools" max-content "list" minmax(12rem, 1fr) / minmax(0, 1fr); gap: var(--space-3) var(--space-5); justify-content: center; }
  .pools { grid-area: pools; display: none; min-height: 0; overflow: auto; }
  .tools { grid-area: tools; display: flex; flex-wrap: wrap; gap: var(--space-3) var(--space-4); }
  .tools > :global(.search) { flex: 1 1 9rem; }
  .pool { flex: 1 1 11.75rem; min-width: 0; }
  .show-narrow { flex: 1 0 10.75rem; }
  .show-wide { display: none; }
  .count { flex: 1 0 auto; align-self: end; display: flex; align-items: center; justify-content: end; gap: var(--space-2); min-height: var(--control-height); white-space: nowrap; }
  .counters { margin-right: auto; white-space: normal; }
  .list { --columns: 3.25rem minmax(0, 2fr) minmax(8rem, 1fr) 7.5rem 3rem; grid-area: list; min-height: 0; }
  .list.tight { --columns: 2.75rem minmax(0, 1fr) minmax(2.75rem, auto); }
  .loading { display: grid; align-content: start; gap: var(--space-1); height: 100%; overflow: hidden; }
  .count [role='status'] { min-width: 10rem; text-align: right; font-variant-numeric: tabular-nums; }
  .list > :global(.frame) { height: 100%; }
  .list > :global(.nothing) { display: grid; overflow: auto; padding: 0 var(--space-4); }
  .months { grid-area: months; min-height: 0; display: grid; grid-template-rows: auto minmax(0, 1fr); gap: var(--space-3); }
  .summary { margin: 0 var(--space-4); padding: var(--space-2) 0 var(--space-4); border-bottom: 1px solid var(--line); }
  .summary h3 { color: var(--gold); font: var(--display-weight) var(--size-h3) / 1.25 var(--font-display); }
  .summary p { margin-top: var(--space-1); color: var(--muted); font-size: var(--size-small); }

  @container page (height < 30rem) {
    .tools, .history { row-gap: var(--space-2); }
  }
  @container page (width < 50rem) { .tools { column-gap: var(--space-3); } }
  @container page (width < 32rem) { .tools > :global(.search) { flex-basis: 100%; } }
  @container page (width < 62rem) { .count { flex: 1 1 100%; } }
  @container page (width >= 50rem) {
    .show-wide { display: block; }
    .show-narrow { display: none; }
    .tools > :global(.search) { flex-basis: 11rem; }
    .pool { flex-basis: 11.5rem; }
  }
  @container page (width >= 62rem) {
    .history { grid-template: "pools tools" max-content "pools list" minmax(12rem, 1fr) / clamp(16.5rem, 22.5cqw, 18rem) minmax(0, 71.5rem); }
    .pools { display: block; }
    .pool, .counters { display: none; }
    .tools > :global(.search) { max-width: 22rem; }
    .roomy { grid-template: "pools tools months" max-content "pools list months" minmax(12rem, 1fr) / clamp(18rem, 15cqw, 20rem) minmax(0, 72rem) clamp(19rem, 19cqw, 28rem); }
  }

  @container page (62rem <= width < 71rem) {
    .show-wide { display: none; }
    .show-narrow { display: block; }
  }

  .head { position: relative; display: grid; grid-template-columns: var(--columns); align-items: center; gap: 0 var(--space-4); height: 2rem; margin-left: var(--date); padding: 0 var(--space-5) 0 var(--space-3); color: var(--muted); }
  .head::after { content: ''; position: absolute; inset: 100% 0 auto calc(0px - var(--date)); border-bottom: 1px solid var(--line); }
  .head .day { position: absolute; left: calc(var(--space-4) - var(--date)); }
  .head .name { grid-column: 2; }
  .head .time { text-align: right; }
  .head.tight { gap: 0 var(--space-2); height: 1.75rem; padding: 0 var(--space-3); }
  .head.tight .day { left: calc(var(--space-3) - var(--date)); }

  /* The date stands in a margin of its own, so that a day is one line of the list and not a bar between its lines. */
  .row { height: 100%; padding-left: var(--date); background: linear-gradient(var(--line), var(--line)) no-repeat var(--date) 0 / 100% 1px; }
  .new-day { background-position: 0 0; }
  .first { background: none; }
  .date { display: grid; align-content: center; box-sizing: border-box; height: 2.75rem; padding-left: var(--space-4); font-size: var(--size-small); line-height: 1.3; white-space: nowrap; }
  .date b { font-weight: 600; }
  .missing { display: flex; align-items: center; height: 100%; max-width: none; padding: 0 var(--space-3); color: var(--muted); font-size: var(--size-small); line-height: 1.3; }
  /* The longer sentence: on one line it is too long to read, on three too high for a row. */
  .answered { max-width: 36rem; }
  .tight { --date: 6.85rem; }
  .date.tight { padding-left: var(--space-3); }
</style>
