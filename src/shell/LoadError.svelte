<script lang="ts">
  // Says it once for every page when something it shows cannot be read, so that no page has to.
  import { catalog, copyErrorDetails, library } from '../lib/state';
  import { Button, Notice } from '../lib/ui';

  const trouble = $derived.by(() => {
    if (library.error && library.outdated) return { error: library.error, title: 'What you see is from before the last change', then: 'The new figures could not be loaded.', again: () => library.reload() };
    if (library.error) return { error: library.error, title: 'This account’s history could not be loaded', then: '', again: () => library.reload() };
    if (catalog.error) return { error: catalog.error, title: 'The game catalog could not be loaded', then: 'Banners may be missing. Your saved history is not affected.', again: () => catalog.reload() };
    return null;
  });
  let busy = $state(false);
  async function retry() {
    busy = true;
    await trouble?.again();
    busy = false;
  }
</script>

{#if trouble}
  <Notice kind="error" title={trouble.title}>
    {trouble.then} {trouble.error.message}
    {#snippet actions()}
      <Button small kind="quiet" icon="copy" onclick={() => copyErrorDetails(trouble.error)}>Copy error details</Button>
      <Button small {busy} onclick={retry}>Try again</Button>
    {/snippet}
  </Notice>
{/if}
