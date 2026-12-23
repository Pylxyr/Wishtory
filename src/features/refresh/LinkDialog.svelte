<script lang="ts">
  // For when Wishtory cannot find the history page by itself. Task U7 builds on this.
  import { refresh, session } from '../../lib/state';
  import { Button, Dialog, Switch, TextField } from '../../lib/ui';

  let link = $state('');
  let full = $state(false);
  let error = $state<string | null>(null);
  let field = $state<TextField>();

  const wrong = (text: string) => (text.trim().startsWith('https://') ? null : 'Paste the whole address, starting with https://.');

  /** The link carries a login key, so it does not stay in the window. */
  function setOpen(open: boolean) {
    refresh.linkOpen = open;
    if (!open) { link = ''; error = null; full = false; }
  }
  function use() {
    error = wrong(link);
    if (error) return field?.focus();
    void refresh.start({ link: link.trim(), full });
    setOpen(false);
  }
</script>

<Dialog bind:open={() => refresh.linkOpen, setOpen} title="Use a history link" width={32.5}>
  <p>
    Use this when Wishtory cannot find the {session.info.short} history page by itself. The link stays on this PC and goes only to the game’s own servers.
  </p>
  <TextField label="History link" hint="The whole address of the page, starting with https://." bind:value={link} bind:error check={wrong} bind:this={field}
    onkeydown={(e) => { if (e.key === 'Enter') use(); }} />
  <Switch label="Download the whole history again" bind:checked={full} />
  {#snippet actions()}
    <Button onclick={() => setOpen(false)}>Cancel</Button>
    <Button kind="primary" onclick={use}>Read pulls from link</Button>
  {/snippet}
</Dialog>
