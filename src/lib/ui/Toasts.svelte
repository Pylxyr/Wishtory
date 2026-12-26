<script lang="ts">
  import { toasts } from '../state/toasts.svelte';
  import ToastList from './ToastList.svelte';

  let newest = 0;

  /** Shown in the top layer, and raised with every message that comes, so that no list that is open covers it. */
  function onTop(node: HTMLElement) {
    const last = Math.max(0, ...toasts.list.filter((t) => t.place === null).map((t) => t.id));
    if (last <= newest && node.matches(':popover-open')) return; // one has gone, perhaps while a dialog lies over the others
    newest = last;
    if (node.matches(':popover-open')) node.hidePopover();
    node.showPopover();
  }
</script>

<div class="toasts" popover="manual" role="region" {@attach onTop} aria-label="Messages"><ToastList place={null} /></div>

<style>
  .toasts {
    --far: max(var(--space-5), (100vw - var(--wide)) / 2); /* in an ultrawide window, no further out than what is being looked at */
    --shadow: var(--float);
    /* The edge around it leaves room for the shadows, which a box that can scroll would cut off. */
    position: fixed; inset: auto calc(var(--far) - var(--space-5)) 0 auto; margin: 0; padding: var(--space-5); border: 0; width: min(26.25rem + 2 * var(--space-5), 100vw);
    max-height: max(10rem, 100vh - var(--bar-height, 0px)); /* they never cover the bar of the page */
    overflow: hidden auto; scrollbar-width: none; background: none; color: inherit; pointer-events: none;
  }
  .toasts:has(:global([aria-expanded='true'])) { scrollbar-width: thin; pointer-events: auto; } /* more than there may be room for */
</style>
