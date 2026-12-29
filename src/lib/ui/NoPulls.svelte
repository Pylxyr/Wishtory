<script lang="ts">
  // For a page of a game without a saved pull: what it will show, and the way to the first refresh.
  import type { Snippet } from 'svelte';
  import { refresh, session } from '../state';
  import Button from './Button.svelte';
  import EmptyState from './EmptyState.svelte';

  interface Props {
    /** Where the page has something better to say than that there are no pulls. */
    title?: string;
    /** What the page will show once there are pulls, in one sentence. */
    children: Snippet;
  }
  let { title, children }: Props = $props();
  const { short, howTo } = $derived(session.info);
</script>

<EmptyState title={title ?? (session.account ? `${session.accountName} has no saved pulls yet` : 'No pulls yet')}>
  <p>{@render children()}</p>
  <p>{howTo} Then come back here and refresh.</p>
  {#snippet actions()}
    <Button kind="primary" busy={refresh.running} onclick={() => refresh.start()}>Refresh from {short}</Button>
    <Button icon="link" onclick={() => refresh.openLink()}>Use a history link</Button>
  {/snippet}
</EmptyState>
