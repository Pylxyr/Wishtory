<script lang="ts">
  // For when Wishtory cannot find the history page by itself. Task U7 builds on this.
  import { INFO } from '../../lib/domain/games';
  import { refresh } from '../../lib/state';
  import { Button, Dialog, Switch, TextField } from '../../lib/ui';

  let link = $state('');
  let full = $state(false);
  let error = $state<string | null>(null);
  let field = $state<TextField>();

  const wrong = (text: string) => (text.trim().startsWith('https://') ? null : 'Paste the whole address, starting with https://.');

  /** The link carries a login key, so it does not stay in the window. */
  function forget() { link = ''; error = null; full = false; }
  function use() {
    error = wrong(link);
    if (error || !refresh.linkGame) return field?.focus();
    void refresh.start({ game: refresh.linkGame, link: link.trim(), full });
    refresh.closeLink();
  }
</script>

<Dialog bind:open={() => refresh.linkGame !== null, (open) => { if (!open) refresh.closeLink(); }} onclose={forget} title="Use a history link" width={32.5}>
  <p>
    Use this when Wishtory cannot find the {refresh.linkGame && INFO[refresh.linkGame].short} history page by itself. The link stays on this PC and goes only to the game’s own servers.
  </p>
  <TextField label="History link" hint="The whole address of the page, starting with https://." bind:value={link} bind:error check={wrong} bind:this={field}
    onkeydown={(e) => { if (e.key === 'Enter') use(); }} />
  <Switch label="Download the whole history again" bind:checked={full} />
  {#snippet actions()}
    <Button onclick={() => refresh.closeLink()}>Cancel</Button>
    <Button kind="primary" onclick={use}>Read pulls from link</Button>
  {/snippet}
</Dialog>
