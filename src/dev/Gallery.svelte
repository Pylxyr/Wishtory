<script lang="ts">
  // Every primitive in every state, in the look of the open game: start the mock and add ?gallery to the address.
  import Look from '../features/settings/Look.svelte';
  import type { PoolKey } from '../lib/backend/types.gen';
  import { counterOf } from '../lib/domain/dial';
  import { groupDigits } from '../lib/domain/format';
  import { guaranteeWords } from '../lib/domain/outcome';
  import { planNotes } from '../lib/domain/plan';
  import { duration } from '../lib/domain/time';
  import { countUp } from '../lib/motion';
  import { catalog, clock, library, prefs, session, toasts } from '../lib/state';
  import {
    Art, Button, Checkbox, Choice, Dial, Dialog, EmptyState, Explain, Facts, GapQuestion, Guarantee, IconButton, ItemIcon, ItemPity, Menu, MiniDial, Notice, NumberField, Outcome, Panel, PullsSaved, SelectField, SidePanel, Skeleton,
    Switch, Tabs, TextField, tip, VirtualList
  } from '../lib/ui';

  let dialog = $state(false), closed = $state(0), long = $state(false), locked = $state(false);
  let nickname = $state('Lumine'), passphrase = $state('four words of mine'), copies = $state<number | null>(1), wrong = $state('http://example.com'), search = $state('');
  const address = (v: string) => (v.startsWith('https://') ? null : 'This does not begin with https://. Paste the whole address.');
  let problem = $state<string | null>(address(''));
  let again = $state(false);
  let form = $state<'first' | 'named' | null>(null), format = $state<'json' | 'csv'>('csv'), file = $state(''), pictures = $state(false);
  let unnamed = $state<string | null>(null), nameField = $state<TextField>();
  const ending = (v: string) => (v.includes('.') ? 'This has an ending. Leave out the dot and what follows it.' : null);
  function saveFile() {
    unnamed = file.trim() ? ending(file) : 'Give the file a name first.';
    if (unnamed) nameField?.focus(); else form = null;
  }
  let tab = $state<'one' | 'two' | 'three'>('one');
  let count = $state(61);
  let picked = $state('Furina');
  let list = $state<VirtualList>();
  const rowHeight = (i: number) => (i % 25 === 0 ? 2.125 : 3);
  let side = $state(false);
  let chosen = $state<PoolKey>('character');
  const pool = $derived(library.pity?.find((p) => p.pool === chosen) ?? library.pity?.[0]);
  const plan = $derived(pool && library.plan(pool.pool, 1));
  const shown = $derived(catalog.items.filter((i) => i.game === session.info.key && i.rarity > 3).slice(0, 14));
  const pools = $derived(library.pity ?? []);
  const five = $derived(catalog.items.filter((i) => i.game === session.info.key && i.rarity === 5));
  const people = $derived(five.filter((i) => i.kind === 'character')), things = $derived(five.filter((i) => i.kind !== 'character'));
  let who = $state(0);
</script>

<div class="wide panels">
  {#snippet link()}<a href="#page">Open the download page</a>{/snippet}
  {#snippet facts()}<Facts facts={[{ name: 'Copies', value: '3, worth Constellation 2' }, { name: 'First', value: 'Dec 15' }, { name: 'Version', value: '0.9.0' }, { name: 'New version', value: link }, { name: 'Not known', value: null }]} />{/snippet}

  <Look />

  <Panel title="Buttons">
    {#snippet actions()}<Button small icon="copy">Copy</Button>{/snippet}
    <div class="row">
      <Button kind="primary">Refresh</Button><Button {@attach tip('As a file for other trackers')}>Export history</Button><Button kind="quiet">Not now</Button><Button kind="danger" icon="trash">Delete account</Button>
    </div>
    <div class="row">
      <Button kind="primary" busy>Refresh</Button><Button disabled>Export history</Button><Button small icon="plus">Add folder</Button>
      <IconButton icon="copy" label="Copy as CSV" keys="Ctrl+C" /><IconButton icon="trash" label="Remove folder" disabled />
    </div>
    <div class="row">
      <Menu label="Example" items={[
        { label: 'Furina', checked: picked === 'Furina', onselect: () => { picked = 'Furina'; } },
        { label: 'Raiden Shogun', value: '1,200 pulls', detail: 'With a second line', checked: picked === 'Raiden Shogun', onselect: () => { picked = 'Raiden Shogun'; } },
        { label: 'Not possible now', detail: 'After the refresh that is running', disabled: true, onselect: () => {} },
        { label: 'Open a dialog', icon: 'info', separate: true, onselect: () => { dialog = true; } }
      ]}>
        {#snippet trigger(props)}<Button {...props} icon="down" id="menu-button">{picked}</Button>{/snippet}
      </Menu>
      <Button onclick={() => { dialog = true; }} id="dialog-button">Open a dialog</Button>
      <Button onclick={() => { long = true; }}>Open a long dialog</Button>
      <Button onclick={() => { form = 'first'; }}>Open a form</Button><Button onclick={() => { form = 'named'; }}>Open a form at its name</Button>
      <span class="note" data-closed={closed}>Dialog closed {closed} times</span>
    </div>
    <div class="row">
      <Button small onclick={() => toasts.ok('Nickname saved.')}>Show a success</Button>
      <Button small id="note-button" onclick={() => toasts.info('A game catalog update is waiting for your review in Settings.')}>Show a note</Button>
      <Button small onclick={() => toasts.error({ code: 'file', message: 'The file could not be read. Check that it is still there, then choose it again.' })}>Show an error</Button>
    </div>
  </Panel>

  <Panel title="Fields">
    <div class="row">
      <TextField label="Nickname" hint="Up to 40 characters." maxlength={40} bind:value={nickname} />
      <TextField label="Address" bind:error={problem} bind:value={wrong} check={address} />
      <TextField label="Search" type="search" bind:value={search} />
      <TextField label="Passphrase" type="password" hint="At least 12 characters." bind:value={passphrase} />
      <NumberField label="Copies" max={7} bind:value={copies} />
      <SelectField label="Sort by" options={[{ value: 'new', label: 'Newest first' }, { value: 'old', label: 'Oldest first' }]} value="new" />
    </div>
    <div class="stack">
      <p class="muted">With <PullsSaved hideLabel /> pulls saved, <b>91% chance</b></p>
      <PullsSaved slider={180} />
      <Switch label="Show animations" hint="Off also stops the backdrop." bind:checked={prefs.motion} />
      <Switch label="Not available" checked={false} disabled /><Switch label="Not available, and on" checked disabled />
      <Checkbox label="Count everything again" hint="Takes a minute." bind:checked={again} />
      <Checkbox label="Not possible now" checked disabled />
    </div>
    <Tabs label="Example tabs" controls="gallery-tab" selected={tab} onselect={(id) => { tab = id; }}
      tabs={[{ id: 'one', label: 'Character' }, { id: 'two', label: 'Weapon', note: 'Something waits here' }, { id: 'three', label: 'Standard' }]} />
    <div id="gallery-tab" role="tabpanel" aria-labelledby="gallery-tab-tab-{tab}">Tab {tab} is open.</div>
  </Panel>

  <Panel title="Pools as tabs">
    {#if library.pity && pool}
      <Tabs label="Pools" controls="gallery-pool" tabs={library.pity.map((p) => ({ id: p.pool, label: p.label, pity: p }))} selected={pool.pool} onselect={(id) => { chosen = id; }}>
        {#snippet tab({ label, pity }, on)}
          {const words = $derived(guaranteeWords(session.game, pity))}
          <span class="count"><span {@attach countUp(() => pity.pity)}></span>{pity.at_least && pity.total ? '+' : ''}</span>
          <span class="two"><b>{label}</b><span class={['small', on ? words?.tone : 'muted']}>{words?.short ?? 'Nothing featured'}</span></span>
        {/snippet}
      </Tabs>
      <div class="stack stage" id="gallery-pool" role="tabpanel" aria-labelledby="gallery-pool-tab-{pool.pool}">
        <p><Guarantee {pool} /></p>
        {#if plan}
          {const notes = $derived(planNotes(session.game, plan))}
          <p class="small muted">Certain within {plan.cdf.length - 1} pulls.{#if notes.length}{' '}<Explain ask="What does this count on?">{notes.join(' ')}</Explain>{/if}</p>
        {/if}
        <div class="row">{#each pool.recent_fives.slice(0, 5) as star, i (pool.five_stars - i)}<ItemPity item={star} odds={pool.featured_odds} />{/each}</div>
        <ul>{#each pool.recent_fives.slice(0, 4) as star, i (pool.five_stars - i)}<li class="result">{star.name}<Outcome outcome={star.outcome} odds={pool.featured_odds} /></li>{/each}</ul>
      </div>
      <GapQuestion gap={{ from: '2026-03-03 18:20:32', to: '2026-09-20 21:04:10', missing: null }} answers={{ saying: undefined, say: async () => {} }} place={undefined} />
    {:else if session.account}<Skeleton height={12} />{/if}
  </Panel>

  <Panel title="Names and values" class="whole">
    {#snippet actions()}<Button small id="details-button" aria-expanded={side} onclick={() => { side = !side; }}>Show details</Button>{/snippet}
    <div style:height="17.5rem">
      <SidePanel open={side} title="Raiden Shogun" onclose={() => { side = false; }}>
        {#snippet beside()}{@render facts()}{/snippet}
        {@render facts()}
      </SidePanel>
    </div>
  </Panel>

  <Panel title="Type and numbers">
    <p class="number" {@attach countUp(() => count)}></p>
    <h1>Heading one, Żółć, Чжун Ли</h1>
    <h2>Heading two, a panel or a page</h2>
    <h3>Guaranteed featured</h3>
    <p>What a page says, in 16. Soft pity in 13, <span class="gold">5★</span> and <span class="purple">4★</span></p>
    <p class="muted small">What goes with it, in 14.</p>
    <p class="note">A time or a note, in 12: 21 December, 18:59</p>
    <Button small onclick={() => { count = count === 61 ? 1234 : 61; }}>Count to another number</Button>
  </Panel>

  <Panel title="Saved data">
    <p data-account={session.account?.uid}>{session.info.name}, {session.account?.uid ?? 'no account'}</p>
    {#if library.pity}
      <ul data-pity>{#each library.pity as pool (pool.pool)}<li>{pool.label}: {pool.pity} of {pool.hard_pity}</li>{/each}</ul>
    {:else if session.account}<Skeleton height={5.625} />{/if}
    {#each catalog.running ?? [] as banner (banner.id)}<p class="muted">{banner.name}{banner.end === null ? '' : `, ${duration(banner.end - clock.now)} left`}</p>{/each}
  </Panel>

  <Panel title="Items">
    <div class="row">
      {#each shown as item (item.id)}<ItemIcon id={item.id} name={item.name} rank={item.rarity} size={3} alone />{/each}
      <ItemIcon id="" name="Unknown item" rank={3} size={3} alone />
    </div>
  </Panel>

  <Panel title="Dials">
    {#each pools.slice(0, 1) as pool (pool.pool)}
      <div class="dials">
        <Dial label={pool.label} rates={pool.rates} {...counterOf(pool)} fours={pool.current_fours} />
        <Dial label="In soft pity" rates={pool.rates} pity={78} fours={[4, 13, 22, 31, 40, 49, 58, 67, 76]} />
        <Dial label="Began before the saved pulls" rates={pool.rates} pity={12} fours={[3]} atLeast />
        <Dial label="Not known" rates={pool.rates} pity={null} />
        <Dial label="Without soft pity" rates={[...Array(49).fill(0.006), 1]} pity={7} />
      </div>
    {/each}
    <div class="row">
      {#each pools as pool (pool.pool)}<MiniDial {...counterOf(pool)} hard={pool.hard_pity} soft={pool.soft_pity} />{/each}
      <MiniDial pity={78} hard={90} soft={74} /><MiniDial pity={12} hard={80} soft={63} atLeast /><MiniDial pity={null} hard={90} soft={74} /><MiniDial pity={7} hard={50} /><MiniDial pity={61} hard={90} soft={74} size={5} />
    </div>
  </Panel>

  <Panel title="Art">
    {#snippet actions()}<Button small onclick={() => { who = (who + 1) % people.length; }}>Show the next one</Button>{/snippet}
    <div class="arts">
      {#if people.length}<Art id={people[who].id} name={people[who].name} alone />{/if}
      {#if things.length}<Art id={things[0].id} name={things[0].name} alone />{/if}
      <Art id="" name="Without a picture" alone />
    </div>
  </Panel>

  <Panel title="Notices">
    <div class="stack">
      <Notice strip title="Reading Character event wish…">Pool 1 of 4, 60 pulls read{#snippet actions()}<Button small>Stop refresh</Button>{/snippet}{#snippet end()}<Button small kind="quiet" icon="down">2 more</Button>{/snippet}</Notice>
      <Notice kind="ok" onclose={() => {}}>10 new pulls saved.</Notice>
      <Notice kind="error" title="Genshin could not be refreshed: the sign-in has ended" onclose={() => {}}>In Genshin, open Wish, then History. Refresh once it loads.{#snippet actions()}<Button small icon="link">Use a history link</Button>{/snippet}</Notice>
      <Skeleton height={3} />
      <EmptyState title="No pulls yet">Refresh to read them from the game.{#snippet actions()}<Button kind="primary">Refresh</Button>{/snippet}</EmptyState>
    </div>
  </Panel>

  <Panel title="50,000 rows" flush>
    {#snippet actions()}<Button small onclick={() => list?.scrollToRow(40_000)}>Go to row 40,000</Button>{/snippet}
    <div style:height="17.5rem">
      <VirtualList label="Example rows" count={50_000} height={rowHeight} remember="gallery" bind:this={list}>
        {#snippet row(i)}<div class={['line', { day: i % 25 === 0 }]}>{i % 25 === 0 ? `Day ${i / 25 + 1}` : `Row ${groupDigits(i)}`}</div>{/snippet}
      </VirtualList>
    </div>
  </Panel>
</div>

<Dialog bind:open={dialog} onclose={() => { closed++; }} confirm {locked} title="Delete Lumine’s 1,200 pulls?">
  <p>A safety copy is kept on this PC, so you can bring them back from Accounts.</p>
  <Switch label="Cannot be closed right now" bind:checked={locked} />
  {#snippet actions()}
    <Button onclick={() => { dialog = false; }}>Keep them</Button>
    <Button kind="danger" onclick={() => { dialog = false; }}>Delete 1,200 pulls</Button>
  {/snippet}
</Dialog>
<!-- With all that a dialog must not start on: a link, a field that cannot be used, and an option that is not the chosen one. -->
<Dialog bind:open={() => form !== null, (open) => { if (!open) form = null; }} title="Save the pulls as a file">
  <p>Each account becomes a file of its own. <a href="#page">What is in it</a></p>
  <TextField label="Folder" value="Documents" disabled />
  <Choice label="Format" options={[{ id: 'json', label: 'UIGF' }, { id: 'csv', label: 'CSV' }]} bind:value={format} />
  <TextField label="Name" bind:value={file} bind:error={unnamed} check={ending} bind:this={nameField} data-autofocus={form === 'named' || undefined} />
  <Checkbox label="Save the pictures too" hint="Takes a minute." bind:checked={pictures} />
  {#snippet actions()}<Button onclick={() => { form = null; }}>Cancel</Button><Button kind="primary" onclick={saveFile}>Save file</Button>{/snippet}
</Dialog>
<Dialog bind:open={long} title="A long one">
  {#each { length: 40 }, i (i)}<p>Line {i + 1} of a text that does not fit on the screen.</p>{/each}
  {#snippet actions()}<Button kind="primary" onclick={() => { long = false; }}>Close it</Button>{/snippet}
</Dialog>

<style>
  .row { display: flex; flex-wrap: wrap; align-items: start; gap: var(--space-3); margin-bottom: var(--space-4); }
  .dials { display: grid; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); gap: var(--space-4); margin-bottom: var(--space-4); }
  .arts { display: grid; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); grid-auto-rows: 16rem; gap: var(--space-3); }
  .stack { display: grid; gap: var(--space-3); }
  .number { max-width: none; font: var(--display-weight) var(--size-number) / 1 var(--font-display); }
  h1 { font-size: var(--size-h1); }
  h1, h2, h3, h3 + p { margin-bottom: var(--space-2); }
  .panels > :global(.whole) { grid-column: 1 / -1; }
  .two { display: grid; line-height: 1.35; }
  .count { min-width: 2.25rem; font: var(--display-weight) var(--size-h2) / 1 var(--font-display); text-align: center; }
  .stage { padding-top: var(--space-4); }
  .stage .row { margin: 0; }
  .result { display: flex; justify-content: space-between; gap: var(--space-4); padding: var(--space-1) 0; }
  .line { display: flex; align-items: center; height: 100%; padding: 0 var(--space-5); border-bottom: 1px solid var(--line); }
  .day { font-weight: 600; background: var(--hover); }
</style>
