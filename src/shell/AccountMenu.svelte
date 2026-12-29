<script lang="ts">
  import { plural } from '../lib/domain/format';
  import { accountName } from '../lib/domain/nickname';
  import { utcLabel } from '../lib/domain/time';
  import { refresh, session, startup } from '../lib/state';
  import { Icon, Menu, type MenuItem } from '../lib/ui';

  const account = $derived(session.account);
  const waits = $derived(refresh.running ? 'After the refresh that is running' : undefined);
  const items = $derived<MenuItem[]>([
    ...session.gameAccounts.map((a) => ({
      label: accountName(a, session.gameAccounts), value: plural(a.pull_count, 'pull'), detail: `${a.uid}, ${utcLabel(a.timezone)}`,
      checked: a.uid === account?.uid, onselect: () => session.pickAccount(a.uid)
    })),
    { label: 'Use a history link', icon: 'link', separate: session.gameAccounts.length > 0, detail: waits, disabled: refresh.running, onselect: () => refresh.openLink() },
    { label: 'Download all pulls again', icon: 'download', detail: waits, disabled: refresh.running, onselect: () => refresh.start({ full: true }) },
    { label: 'Import or export', icon: 'transfer', separate: true, onselect: () => session.openPage('transfer') },
    { label: 'Manage accounts', icon: 'accounts', onselect: () => session.openPage('accounts') }
  ]);
</script>

<!-- Right after the pages. What the bar has free is beside Refresh, which grows into it; the name wraps before anything else moves. -->
<div class="room">
  {#if startup.phase === 'ready'}<Menu label="Account" {items}>
    {#snippet trigger(props)}
      <button type="button" class="account" {...props}>
        <span class="visually-hidden">Account:</span>
        <Icon name="accounts" size={1} />
        <span class="name">{session.accountName ?? 'No account yet'}</span>
        <Icon name="down" size={1} />
      </button>
    {/snippet}
  </Menu>{/if}
</div>

<style>
  /* It asks for little, so that the bar stays one row, and then takes all the name needs before Refresh gets the rest. */
  .room { display: flex; flex: 1000 1 10rem; max-width: max-content; min-width: 0; }
  .account { display: flex; align-items: center; gap: var(--space-2); min-width: 0; min-height: var(--control-height); margin-block: var(--space-1); padding: 0 var(--space-2); border-radius: var(--radius-control); color: var(--muted); text-align: left; }
  .account::before { content: '\200b'; margin-right: calc(-1 * var(--space-2)); } /* the line it stands on is the one of its words, not of the sign */
  .account[aria-expanded='true'] { color: var(--text); background: var(--hover); }
  @media (hover: hover) and (pointer: fine) { .account:hover { color: var(--text); background: var(--hover); } }
  /* Never cut off: a long name takes more lines. They are not balanced, or the arrow would stand far from their end. */
  .name { font-weight: 500; line-height: 1.2; overflow-wrap: anywhere; }
</style>
