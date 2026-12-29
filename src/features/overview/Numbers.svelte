<script lang="ts">
  // The dial of a pool and what it means, in the order a player asks: is the next one guaranteed, how far is soft pity, are my
  // saved pulls enough, and how did the last ones go. A stage that stands aside has only the first two.
  import type { Snippet } from 'svelte';
  import type { PoolPity } from '../../lib/backend/types.gen';
  import { counterOf } from '../../lib/domain/dial';
  import { inSoftPity } from '../../lib/domain/pity';
  import { planNotes } from '../../lib/domain/plan';
  import { accountKey, clock, library, prefs, session } from '../../lib/state';
  import { Dial, Explain, Guarantee, Icon, ItemIcon, ItemPity, PullsSaved, Ranked, Skeleton } from '../../lib/ui';
  import Missing from './Missing.svelte';
  import { nameOf } from './names';
  import { chanceWords, fourWords, markWords, missingPulls, softPityWords, sureWords } from './words';

  interface Props {
    /** null while it is loading. */
    pool: PoolPity | null;
    /** The rate-up 4★ of its banners. */
    fours: string[];
    /** The last 5★ stands on the stage itself. */
    lastShown: boolean;
    /** Names the pool, on a stage that stands aside. */
    title?: Snippet;
  }
  let { pool, fours, lastShown, title }: Props = $props();

  const star = $derived(session.info.r5);
  /** What cannot be known is said in whole sentences. */
  const unsure = $derived(pool !== null && pool.featured_odds !== null && pool.guaranteed === null);
  const soft = $derived(pool && softPityWords(pool)), missing = $derived(pool && missingPulls(pool, clock.now));
  const four = $derived(pool && fourWords(session.game, pool));
  const saved = $derived(session.account ? prefs.pullsToSpend[accountKey(session.account)] ?? null : null);
  const plan = $derived(title || !pool ? null : library.plan(pool.pool, 1));
  const chance = $derived(plan && saved !== null ? chanceWords(session.game, plan, saved) : null);
  const notes = $derived(plan ? planNotes(session.game, plan) : []);
  const skip = $derived(lastShown ? 1 : 0), last = $derived(pool?.recent_fives.slice(skip, skip + 5) ?? []);
  const marks = $derived(pool ? markWords(last, pool.featured_odds) : []);
</script>

<!-- While it is loading the outline stands where the dial and its words will be. -->
<div class={['numbers', { aside: title, gap: missing, prose: missing || unsure }]}>
  <div class="dial"><div>
    {#if !pool}<Skeleton ring />
    {:else}<Dial label={pool.label} rates={pool.rates} {...counterOf(pool)} fours={pool.current_fours} saved={title ? 0 : saved ?? 0} />{/if}
  </div></div>
  <div class="words">
    <div class="says">
      {@render title?.()}
      {#if !pool}<Skeleton height={1.5} width={12} /><Skeleton width={8} />{:else}
      {#if pool.featured_odds !== null}<p class={['headline', { gold: pool.guaranteed }]}><Guarantee {pool} /></p>{/if}
      {#if soft}<p class={[pool.featured_odds === null ? 'headline' : 'soft', { gold: inSoftPity(pool) }]}>{soft}</p>{/if}
      {#if missing}<Missing {missing} aside={!!title} />{/if}
      {/if}
    </div>
    {#if !title}
      <div class="saved">
        <!-- The field says "Pulls saved" by itself to who hears it. -->
        <p><span aria-hidden="true">With</span> <PullsSaved hideLabel /> <span aria-hidden="true">pulls saved</span></p>
        <div aria-live="polite"><p class="chance">
          {#if chance}<b>{chance.chance}</b> <span class="of small"><Ranked text={chance.of} /></span>{#if notes.length}{' '}<Explain ask="How sure?">
            {#each notes as note (note)}<span class="reason"><Ranked text={note} /></span>{/each}
          </Explain>{/if}
          {:else if saved === null}<span class="muted">Enter yours to see your chance</span>{:else}&nbsp;{/if}
        </p><p class="sure muted small">{plan ? sureWords(plan, saved) : '\u00a0'}</p></div>
      </div>
      {#if pool && last.length}
        <div class="last">
          <ul class="row">{#each last as item, i (pool.five_stars - skip - i)}<li><ItemPity {item} odds={pool.featured_odds} size={2.5} /></li>{/each}</ul>
          <div class="note key">
            <p>{lastShown ? 'The ones before it' : 'Pulls each took'}{marks.length ? ':' : ', newest first'}</p>
            {#if marks.length}<p class="marks">
              {#each marks as { mark, tone, text }, i (mark)}
                <span class="mark"><span class={tone || 'plain'}><Icon name={mark} size={0.75} /></span>{text}{i < marks.length - 1 ? ',' : ''}</span>
              {/each}
              {#if marks.some(({ mark }) => mark === 'unknown')}<Explain><Ranked text={`Nothing shows whether it was won or guaranteed: that depends on the ${star} before it, or on who was featured then.`} /></Explain>{/if}
            </p>{/if}
          </div>
        </div>
      {:else}<p class="last muted small"><Ranked text={pool && !pool.five_stars ? `No ${star} from here is saved yet.` : ''} /></p>{/if}
      <div class="fours">
        {#if four}<span class="small"><Ranked text={four} /></span>{/if}
        {#if fours.length}<span class="row">{#each fours as id (id)}<ItemIcon {id} name={nameOf(id, 4)} rank={4} size={2} alone />{/each}</span>{/if}
      </div>
    {/if}
  </div>
</div>

<style>
  /* Every pool has the room that most of them need, so the dial and the field stay where they are when another one comes. */
  .numbers {
    --headline: var(--size-h2); --soft: 1rem; --last: 5.15rem; min-width: 0; min-height: 0; height: 100%;
    display: grid; grid-template-rows: minmax(0, var(--dial)) auto; align-content: center; gap: var(--space-4);
  }
  /* The dial takes the height its words leave, up to the size it has on this stage. */
  .dial { container-type: size; display: grid; place-items: center; }
  .dial > div { width: min(100cqw, 100cqh); }
  .words { display: grid; justify-items: center; gap: var(--space-4); --control-height: var(--control-height-small); }
  .says {
    display: grid; align-content: center; justify-items: center; gap: var(--space-1);
    min-height: calc(1.25 * var(--headline) + var(--space-1) + 1.5 * var(--soft));
  }
  .aside .says { min-height: 0; }
  .says p :global(button) { position: relative; z-index: 2; } /* above the stage, which is a button as a whole when it stands aside */
  /* Sentences begin at one edge, all of them together under the middle of the dial. */
  .prose .words { justify-self: center; max-width: 23rem; }
  .prose .headline { text-wrap: balance; }
  .prose :is(.words, .says, .last) { justify-items: start; }
  .prose :is(.fours, .key, .marks) { justify-content: start; }
  .headline { font-size: var(--headline); line-height: 1.25; }
  .soft { font-size: var(--soft); }
  .headline.gold { font-weight: 600; }
  .saved { display: grid; gap: var(--space-1); }
  .chance b { font-size: var(--size-h3); }
  .reason { display: block; }
  .reason + .reason { margin-top: var(--space-2); }
  .last { display: grid; align-content: start; justify-items: center; gap: var(--space-1); min-height: var(--last); }
  /* What the numbers are, and what their marks are: under each other where there is no room beside. */
  .key, .marks { display: flex; flex-wrap: wrap; justify-content: center; column-gap: 0.375rem; }
  .mark { display: flex; align-items: center; gap: 0.125rem; white-space: nowrap; }
  .mark > span { display: flex; }
  .plain { color: var(--text); }
  .row { display: flex; justify-content: center; gap: var(--space-3); }
  .fours {
    min-height: 2rem; display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: var(--space-2) var(--space-3);
    color: var(--muted);
  }
  .fours .row { gap: var(--space-1); }

  /* Captions go first where it is low. */
  @container stage (height < 48rem) { .fours { display: none; } }
  @container stage (height < 40rem) { .sure { display: none; } }
  @container stage (width < 68.5rem) { .numbers { --last: 6.2rem; } } /* the marks need a line of their own there */
  @container style(--under: 1) { .numbers { --last: 5.15rem; } }
  @container stage (height < 35rem) {
    .numbers { --headline: var(--size-h3); --soft: var(--size-small); --last: 3.85rem; }
    .numbers, .words { gap: var(--space-2); }
    .chance b { font-size: var(--size-body); }
    .last .note { display: none; }
  }
  @container stage (height < 27rem) {
    .of, .gap .last { display: none; }
    /* What is asked or said there comes on top of the rest, so the lines stand closer and the dial keeps its size. It is open below. */
    .gap { gap: 0; --missing-gap: var(--space-1); }
    .gap .says { line-height: 1.35; }
    .gap .saved { gap: 0; }
  }
  /* Under the art its words stand beside it, so that the art keeps the larger part. */
  @container style(--under: 1) {
    .numbers { grid-template: auto / minmax(0, var(--dial)) minmax(0, 20.5rem); justify-content: center; align-items: center; gap: var(--space-6); height: auto; }
    .dial { height: var(--dial); }
    .words, .says, .last { justify-items: start; }
    .row, .fours, .key, .marks { justify-content: start; }
  }
  /* Too narrow for both, as in a small window that was zoomed in: the page scrolls there, so the words go below. */
  @container stage (width < 30rem) {
    .numbers { --dial: min(60cqw, 14rem); grid-template: auto auto / minmax(0, 1fr); gap: var(--space-4); }
    .words, .says, .last { justify-items: center; }
    .row, .fours { flex-wrap: wrap; }
    .row, .fours, .key, .marks { justify-content: center; }
  }
</style>
