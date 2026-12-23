<script lang="ts">
  // Says it once for every page when the open account's history cannot be read, so that no page has to.
  import { isGamePage } from '../lib/domain/pages';
  import { library, session, toasts } from '../lib/state';
  import { Button, Notice } from '../lib/ui';

  let busy = $state(false);
  async function again() {
    busy = true;
    try { await library.reload(); } catch (e) { toasts.error(e); }
    busy = false;
  }
</script>

{#if library.error && isGamePage(session.page)}
  <Notice kind="error" title="This account’s history could not be loaded">
    {library.error?.message}
    {#snippet actions()}<Button small {busy} onclick={again}>Try again</Button>{/snippet}
  </Notice>
{/if}
