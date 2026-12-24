<script lang="ts">
  // For when Wishtory cannot find the history page by itself. Task U7 builds on this.
  import { INFO } from '../../lib/domain/games';
  import { refresh } from '../../lib/state';
  import { Button, Checkbox, Dialog, TextField } from '../../lib/ui';

  let link = $state('');
  let full = $state(false);
  let error = $state<string | null>(null);
  let field = $state<TextField>();

  function wrong(text: string): string | null {
    if (!text.trim()) return 'Paste the address first.';
    return text.trim().startsWith('https://') ? null : 'This does not begin with https://. Paste the whole address.';
  }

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
    For when Wishtory cannot find your {refresh.linkGame && INFO[refresh.linkGame].short} history by itself. What you paste goes only to the game’s own servers and is not kept.
  </p>
  <TextField label="Address" hint="Starts with https://" bind:value={link} bind:error check={wrong} bind:this={field}
    onkeydown={(e) => { if (e.key === 'Enter' && !e.repeat) use(); }} />
  <Checkbox label="Download all pulls again" bind:checked={full} />
  {#snippet actions()}
    <Button onclick={() => refresh.closeLink()}>Cancel</Button>
    <Button kind="primary" onclick={use}>Read pulls</Button>
  {/snippet}
</Dialog>
