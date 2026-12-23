<script lang="ts">
  // Says it once for every page when something it shows cannot be read, so that no page has to.
  import { copyErrorDetails, library } from '../lib/state';
  import { Button, Notice } from '../lib/ui';

  let busy = $state(false);
  async function again() {
    busy = true;
    await library.reload();
    busy = false;
  }
</script>

{#if library.error}
  <Notice kind="error" title={library.outdated ? 'What you see is from before the last change' : 'This account’s history could not be loaded'}>
    {library.outdated ? 'The new figures could not be loaded.' : ''} {library.error.message}
    {#snippet actions()}
      <Button small kind="quiet" icon="copy" onclick={() => copyErrorDetails(library.error)}>Copy error details</Button>
      <Button small {busy} onclick={again}>Try again</Button>
    {/snippet}
  </Notice>
{/if}
