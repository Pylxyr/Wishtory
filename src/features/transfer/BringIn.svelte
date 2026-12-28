<script lang="ts">
  import { fileSize, plural } from '../../lib/domain/format';
  import { importWords } from '../../lib/domain/saved';
  import { Button, CopyDetails, Notice, Panel } from '../../lib/ui';
  import { importing } from './importing.svelte';
  import Warnings from './Warnings.svelte';

  const operation = $derived(importing.operation);
  const done = $derived(importing.last);
  const words = $derived(done && importWords(done));
  const step = $derived(operation.kind === 'reading'
    ? operation.cancel === 'requested' ? 'Cancelling import' : 'Reading the file'
    : operation.kind === 'saving' ? 'Saving pulls' : '');
  const count = $derived.by(() => {
    if (operation.kind !== 'reading' && operation.kind !== 'saving') return '';
    if (operation.rows) return plural(operation.rows, 'row');
    return operation.kind === 'reading' && operation.bytes ? fileSize(operation.bytes) : '';
  });

  let actions: HTMLDivElement;
  $effect.pre(() => {
    if (operation.kind !== 'reading' && actions?.querySelector('[data-cancel]:focus')) {
      actions.querySelector('button')?.focus({ preventScroll: true });
    }
  });
</script>

<Panel title="Bring your history in">
  <p>Choose a UIGF, SRGF or Paimon.moe file saved as <b>.json</b>.</p>
  <p class="muted">Wishtory adds missing pulls and keeps the ones you already have.</p>
  <div class="go" bind:this={actions}>
    <Button kind="primary" icon="download" busy={importing.busy} onclick={() => importing.choose()}>
      {step || (operation.kind === 'failed' ? 'Try again' : 'Choose a file')}
    </Button>
    {#if operation.kind === 'reading'}
      <Button data-cancel busy={operation.cancel === 'requested'} onclick={() => importing.cancel()}>Cancel</Button>
    {/if}
    {#if count}<span class="digits">{count} read</span>{/if}
  </div>

  <!-- Announce a stage once. Counts change frequently and the list of remarks can be very long. -->
  <div class="visually-hidden" role="status" aria-atomic="true">
    {#if step}{step}
    {:else if operation.kind === 'complete' && words}Import complete. {words.headline}. {words.detail}
    {:else if operation.kind === 'cancelled'}Import cancelled. Nothing was changed.{/if}
  </div>
  {#if operation.kind === 'failed'}
    {const error = $derived(operation.error)}
    {#snippet details()}<CopyDetails problem={error} />{/snippet}
    <div class="feedback">
      <Notice kind="error" title="The file was not imported" end={['database', 'api', 'other'].includes(error.code) ? details : undefined}>
        <bdi>{error.message}</bdi>
      </Notice>
    </div>
  {:else if operation.kind === 'reading' && operation.cancel === 'failed'}
    <div class="feedback"><Notice kind="error" title="Could not cancel the import">Press Cancel to try again.</Notice></div>
  {:else if operation.kind === 'cancelled'}
    <p class="feedback">Import cancelled. Nothing was changed.</p>
  {/if}

  {#if done && words}
    <div class="feedback" aria-live="off">
      {#if operation.kind !== 'idle' && operation.kind !== 'complete'}<h3>Last import</h3>{/if}
      <Notice kind={done.added || !done.skipped ? 'ok' : 'info'} title={words.headline}>
        <p>{words.detail}</p>
        {#if done.warnings.length}
          {#key done}<Warnings warnings={done.warnings} />{/key}
        {/if}
      </Notice>
    </div>
  {/if}
</Panel>

<style>
  .go { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-3); margin-top: var(--space-4); }
  .feedback { margin-top: var(--space-4); }
  h3 { margin-bottom: var(--space-2); }
</style>
