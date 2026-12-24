<script lang="ts">
  // The strip under the page bar: what a refresh is doing, and how it ended. Task U7 builds on this.
  import { INFO } from '../../lib/domain/games';
  import { plural } from '../../lib/domain/format';
  import { refreshHelp } from '../../lib/domain/refresh-help';
  import { refresh, session } from '../../lib/state';
  import { Button, Notice } from '../../lib/ui';

  const now = $derived(refresh.state);
  /** Named only when another game than the one on screen is meant. */
  const game = $derived(now.phase === 'idle' || now.game === session.game ? '' : `${INFO[now.game].short}: `);
  const help = $derived(now.phase === 'failed' ? refreshHelp(now.error.code, now.game) : null);
</script>

{#if now.phase === 'running'}
  <Notice>
    {game}{now.message}
    {#if now.progress}<span class="muted" aria-live="off">Pool {now.progress.pool_index + 1} of {now.progress.pool_count}, {plural(now.progress.pulls, 'pull')} read</span>{/if}
    {#snippet actions()}<Button small busy={now.cancelling} onclick={() => refresh.cancel()}>Stop refresh</Button>{/snippet}
  </Notice>
{:else if now.phase === 'done'}
  <Notice kind="ok" onclose={() => refresh.dismiss()}>
    {game}{now.summary.added ? `${plural(now.summary.added, 'new pull')} saved.` : 'No new pulls since the last refresh.'}
    {#if now.summary.repeats_removed}<div class="muted">{plural(now.summary.repeats_removed, 'pull')} from a file had been saved twice. The doubles are gone, so totals and pity may have changed.</div>{/if}
    {#if now.summary.warning}<div class="muted">{now.summary.warning}</div>{/if}
  </Notice>
{:else if now.phase === 'cancelled'}
  <Notice onclose={() => refresh.dismiss()}>{game}Refresh stopped. Everything saved before is still there.</Notice>
{:else if now.phase === 'failed'}
  <Notice kind="error" title="{INFO[now.game].short} could not be refreshed" onclose={() => refresh.dismiss()}>
    {now.error.message}{#if help}<div class="muted">{help}</div>{/if}
    {#snippet actions()}<Button small icon="link" onclick={() => refresh.openLink(now.game)}>Use a history link</Button>{/snippet}
  </Notice>
{/if}
