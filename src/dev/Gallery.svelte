<script lang="ts">
  // Every primitive in every state, in the look of the open game: start the mock and add ?gallery to the address.
  import { groupDigits } from '../lib/domain/format';
  import { duration } from '../lib/domain/time';
  import { THEMES } from '../lib/domain/themes';
  import { countUp } from '../lib/motion';
  import { catalog, clock, library, prefs, session, toasts } from '../lib/state';
  import {
    Button, Choice, Dialog, EmptyState, IconButton, ItemIcon, Menu, Notice, Panel, SelectField, Skeleton, Switch, Tabs, TextField, VirtualList
  } from '../lib/ui';

  let dialog = $state(false), long = $state(false), locked = $state(false);
  let nickname = $state('Lumine'), wrong = $state('http://example.com');
  let tab = $state<'one' | 'two' | 'three'>('one');
  let count = $state(61);
  let picked = $state('Furina');
  let list = $state<VirtualList>();
  const rowHeight = (i: number) => (i % 25 === 0 ? 34 : 48);
  const shown = $derived(catalog.items.filter((i) => i.game === session.info.key && i.rarity > 3).slice(0, 14));
</script>

<div class="gallery">
  <Panel title="Look">
    <div class="row">
      <Choice label="Brightness" options={[{ id: 'system', label: 'System' }, { id: 'dark', label: 'Dark' }, { id: 'light', label: 'Light' }]} bind:value={prefs.mode} />
      <SelectField label="Theme" options={[{ value: 'game', label: 'Follow the game' }, ...THEMES.map((t) => ({ value: t.id, label: t.name }))]} bind:value={prefs.themeId} />
    </div>
    <Switch label="Animations" hint="Off makes every change happen at once and holds the backdrop still." bind:checked={prefs.motion} />
    <Switch label="Not available" checked={false} disabled />
  </Panel>

  <Panel title="Buttons">
    {#snippet actions()}<Button small icon="copy">Copy</Button>{/snippet}
    <div class="row">
      <Button kind="primary">Refresh</Button><Button>Export history</Button><Button kind="quiet">Not now</Button><Button kind="danger" icon="trash">Delete account</Button>
    </div>
    <div class="row">
      <Button kind="primary" busy>Refreshing</Button><Button disabled>Export history</Button><Button small icon="plus">Add folder</Button>
      <IconButton icon="copy" label="Copy the link" /><IconButton icon="trash" label="Remove" disabled />
    </div>
    <div class="row">
      <Menu label="Example" items={[
        { label: 'Furina', checked: picked === 'Furina', onselect: () => { picked = 'Furina'; } },
        { label: 'Raiden Shogun', detail: 'With a second line', checked: picked === 'Raiden Shogun', onselect: () => { picked = 'Raiden Shogun'; } },
        { label: 'Not possible now', disabled: true, onselect: () => {} },
        { label: 'Open a dialog', icon: 'info', separate: true, onselect: () => { dialog = true; } }
      ]}>
        {#snippet trigger(props)}<Button {...props} icon="down" id="menu-button">{picked}</Button>{/snippet}
      </Menu>
      <Button onclick={() => { dialog = true; }} id="dialog-button">Open a dialog</Button>
      <Button onclick={() => { long = true; }}>Open a long dialog</Button>
    </div>
    <div class="row">
      <Button small onclick={() => toasts.ok('Nickname saved.')}>Show a success</Button>
      <Button small onclick={() => toasts.info('A game catalog update is waiting for your review in Settings.')}>Show a note</Button>
      <Button small onclick={() => toasts.error({ code: 'file', message: 'The file could not be read. Check that it is still there, then choose it again.' })}>Show an error</Button>
    </div>
  </Panel>

  <Panel title="Fields">
    <div class="row">
      <TextField label="Nickname" hint="Shown in place of the UID." maxlength={40} bind:value={nickname} />
      <TextField label="History link" error="Paste the whole address, starting with https://." bind:value={wrong} />
      <TextField label="Search items" hideLabel type="search" placeholder="Search items" value="" />
    </div>
    <Tabs label="Example tabs" controls="gallery-tab" selected={tab} onselect={(id) => { tab = id; }}
      tabs={[{ id: 'one', label: 'Character' }, { id: 'two', label: 'Weapon', note: 'Something waits here' }, { id: 'three', label: 'Standard' }]} />
    <div id="gallery-tab" role="tabpanel" aria-labelledby="tab-{tab}">Tab {tab} is open.</div>
  </Panel>

  <Panel title="Type and numbers">
    <p class="number" {@attach countUp(() => count)}></p>
    <p style:font-size="var(--size-h3)" style:font-weight="600">Guaranteed featured</p>
    <p class="muted">Soft pity in 13, <span class="gold">5★</span> and <span class="purple">4★</span></p>
    <h1>Heading one, Żółć, Чжун Ли</h1>
    <Button small onclick={() => { count = count === 61 ? 1234 : 61; }}>Count to another number</Button>
  </Panel>

  <Panel title="Saved data">
    <p data-account={session.account?.uid}>{session.info.name}, {session.account?.uid ?? 'no account'}</p>
    {#if library.pity}
      <ul data-pity>{#each library.pity as pool (pool.pool)}<li class="digits">{pool.label}: {pool.pity} of {pool.hard_pity}</li>{/each}</ul>
    {:else if library.error}<Notice kind="error" title="The history could not be loaded">{library.error.message}</Notice>
    {:else if session.account}<Skeleton height={90} />{/if}
    {#each catalog.running as banner (banner.id)}<p class="muted">{banner.name}, {duration(banner.end - clock.now)} left</p>{/each}
  </Panel>

  <Panel title="Items">
    <div class="row">
      {#each shown as item (item.id)}<ItemIcon id={item.id} name={item.name} rank={item.rarity} size={48} alone />{/each}
      <ItemIcon id="" name="Unknown item" rank={3} size={48} alone />
    </div>
  </Panel>

  <Panel title="Notices">
    <div class="stack">
      <Notice>Reading Character event wish…{#snippet actions()}<Button small>Cancel</Button>{/snippet}</Notice>
      <Notice kind="ok" onclose={() => {}}>10 new pulls saved.</Notice>
      <Notice kind="error" title="Genshin could not be refreshed" onclose={() => {}}>The sign-in in the history link has ended.{#snippet actions()}<Button small icon="link">Use a history link</Button>{/snippet}</Notice>
      <Skeleton height={48} />
      <EmptyState title="No pulls yet">Refresh to read them from the game.{#snippet actions()}<Button kind="primary">Refresh</Button>{/snippet}</EmptyState>
    </div>
  </Panel>

  <Panel title="50,000 rows" flush>
    {#snippet actions()}<Button small onclick={() => list?.scrollToRow(40_000)}>Go to row 40,000</Button>{/snippet}
    <div style:height="280px">
      <VirtualList label="Example rows" count={50_000} height={rowHeight} remember="gallery" bind:this={list}>
        {#snippet row(i)}<div class={['line', { day: i % 25 === 0 }]}>{i % 25 === 0 ? `Day ${i / 25 + 1}` : `Row ${groupDigits(i)}`}</div>{/snippet}
      </VirtualList>
    </div>
  </Panel>
</div>

<Dialog bind:open={dialog} title="Delete Lumine’s 1,200 pulls?">
  <p>A safety copy is kept on this PC, so you can bring them back from Accounts.</p>
  <Switch label="Cannot be closed right now" bind:checked={locked} />
  {#snippet actions()}
    <Button onclick={() => { dialog = false; }}>Keep them</Button>
    <Button kind="danger" onclick={() => { dialog = false; }}>Delete 1,200 pulls</Button>
  {/snippet}
</Dialog>
<Dialog bind:open={long} title="A long one">
  {#each { length: 40 }, i (i)}<p>Line {i + 1} of a text that does not fit on the screen.</p>{/each}
  {#snippet actions()}<Button kind="primary" onclick={() => { long = false; }}>Close it</Button>{/snippet}
</Dialog>

<style>
  .gallery { display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: var(--space-4); align-items: start; }
  .row { display: flex; flex-wrap: wrap; align-items: start; gap: var(--space-3); margin-bottom: var(--space-4); }
  .stack { display: grid; gap: var(--space-3); }
  .number { font: var(--number-weight) var(--size-number) / 1 var(--font-display); }
  h1 { font-size: var(--size-h1); margin: var(--space-3) 0; }
  .line { display: flex; align-items: center; height: 100%; padding: 0 var(--space-5); border-bottom: 1px solid var(--line); }
  .day { font-weight: 600; background: var(--hover); }
</style>
