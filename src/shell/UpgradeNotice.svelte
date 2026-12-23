<script lang="ts">
  // Told once after an upgrade changed what is counted. There is no way back to offer: bringing the copy back would settle
  // the same pulls again.
  import { backend } from '../lib/backend/client';
  import { plural } from '../lib/domain/format';
  import { startup, toasts } from '../lib/state';
  import { Button, Notice } from '../lib/ui';

  const notice = $derived(startup.upgrade);
  const failing = (what: () => Promise<void>) => () => what().catch((e) => toasts.error(e));
</script>

{#if notice}
  <Notice title="{plural(notice.pulls_saved_twice, 'pull')} had been saved twice" onclose={failing(() => startup.dismissUpgrade())}>
    Once from a Paimon.moe file and once from the game. Every pull is now kept once, so totals and pity may have changed. The untouched original is kept as a file.
    {#snippet actions()}<Button small onclick={failing(backend.openSafetyFolder)}>Show the file</Button>{/snippet}
  </Notice>
{/if}
