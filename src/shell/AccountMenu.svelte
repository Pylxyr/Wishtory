<script lang="ts">
  import { plural } from '../lib/domain/format';
  import { utcLabel } from '../lib/domain/time';
  import { refresh, session } from '../lib/state';
  import { Icon, Menu, type MenuItem } from '../lib/ui';

  const account = $derived(session.account);
  const items = $derived<MenuItem[]>([
    ...session.gameAccounts.map((a) => ({
      label: a.nickname || a.uid, detail: `${a.nickname ? `${a.uid}, ` : ''}${utcLabel(a.timezone)}, ${plural(a.pull_count, 'pull')}`,
      checked: a.uid === account?.uid, onselect: () => session.pickAccount(a.uid)
    })),
    { label: 'Use a history link', icon: 'link', separate: session.gameAccounts.length > 0, disabled: refresh.running, onselect: () => { refresh.linkOpen = true; } },
    { label: 'Download the whole history again', icon: 'download', disabled: refresh.running, onselect: () => refresh.start({ full: true }) },
    { label: 'Import and export', icon: 'transfer', separate: true, onselect: () => session.openPage('transfer') },
    { label: 'Manage accounts', icon: 'accounts', onselect: () => session.openPage('accounts') }
  ]);
</script>

<Menu label="Account" {items}>
  {#snippet trigger(props)}
    <button type="button" class="account" {...props}>
      <span class="visually-hidden">Account:</span>
      {#if account}
        {#if account.nickname}<span class="nickname">{account.nickname}</span>{/if}
        <span class={{ uid: account.nickname }}>{account.uid}</span>
      {:else}No account yet{/if}
      <Icon name="down" size={16} />
    </button>
  {/snippet}
</Menu>

<style>
  .account { display: flex; align-items: center; gap: 6px; min-width: 0; min-height: 36px; padding: 0 8px; border-radius: var(--radius-control); color: var(--muted); white-space: nowrap; }
  .account:hover, .account[aria-expanded='true'] { color: var(--text); background: var(--hover); }
  .nickname { max-width: 16ch; overflow: hidden; text-overflow: ellipsis; }
  /* The menu shows it in full; next to a nickname it is the first thing to go. */
  @media (max-width: 1100px) { .uid { display: none; } }
</style>
