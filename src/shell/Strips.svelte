<script lang="ts">
  // What concerns the whole app stands in one strip above the page: the most urgent message, and the others behind a button.
  import { copyErrorDetails } from '../lib/state';
  import { giveBack, lastByKey } from '../lib/ui/hand-on';
  import { Button, IconButton, Notice } from '../lib/ui';
  import { messages, type Strip } from './messages.svelte';

  const first = $derived(messages.list.at(0));
  const others = $derived(messages.list.slice(1));
  const id = 'more-messages';
  let now: HTMLElement;
  let open = $state(false);

  /** Keeps the list right under the first one and as wide, also when another one comes first. The page stays where it is. */
  function below(node: HTMLElement) {
    const put = () => {
      const { left, bottom, width } = now.getBoundingClientRect();
      Object.assign(node.style, { left: `${left}px`, top: `${bottom}px`, width: `${width}px`, maxHeight: `calc(100vh - ${bottom}px - var(--space-3))` });
    };
    const size = new ResizeObserver(put);
    size.observe(now);
    node.addEventListener('beforetoggle', put);
    return () => {
      size.disconnect();
      open = false; // the last of them is settled, and a list that is gone does not say that it has closed
    };
  }
  function toggled(e: ToggleEvent & { currentTarget: HTMLElement }) {
    open = e.newState === 'open';
    // The browser gives focus back to the button that was pressed. That one is gone if another message has come first since.
    // A click beside the list says where somebody wants to go on, and that is not this button.
    const at = document.activeElement;
    if (!open && lastByKey() && (at === document.body || e.currentTarget.contains(at))) giveBack(e.currentTarget);
  }
</script>

<svelte:window onresize={() => { if (open) document.getElementById(id)?.hidePopover(); }} />

{#snippet message({ kind, title, text, count, action, problem, close }: Strip, more: number)}
  <Notice strip {kind} {title} onclose={close}>
    {#if count}<span aria-live="off">{count}</span>{:else}{text}{/if}
    {#snippet actions()}
      {#if action}<Button small icon={action.icon} busy={action.busy} onclick={action.run}>{action.label}</Button>{/if}
      {#if problem}<IconButton icon="copy" label="Copy error details" onclick={() => copyErrorDetails(problem)} />{/if}
    {/snippet}
    {#snippet end()}
      {#if more}<Button small kind="quiet" icon="down" popovertarget={id} aria-expanded={open}>{more} more<span class="visually-hidden"> {more === 1 ? 'message' : 'messages'}</span></Button>{/if}
    {/snippet}
  </Notice>
{/snippet}

<div class="strips" data-messages>
  <!-- Always there, so that a screen reader hears what is added to it. -->
  <div aria-live="polite" bind:this={now}>{#key first?.id}{#if first}{@render message(first, others.length)}{/if}{/key}</div>
  {#if others.length}
    <!-- Read by whoever opens it, and not read out at once. That there is one more, the button above says. -->
    <div class="others" {id} popover="auto" aria-live="off" ontoggle={toggled} {@attach below}>
      {#each others as strip (strip.id)}{@render message(strip, 0)}{/each}
    </div>
  {/if}
</div>

<style>
  .strips { padding: 0 var(--gutter); }
  .others {
    position: fixed; inset: auto; margin: var(--space-1) 0 0; padding: 0; overflow: hidden auto; border: var(--stroke) solid var(--line); border-radius: var(--radius-control);
    background: var(--panel-2); color: var(--text); box-shadow: var(--float); animation: open var(--quick) var(--ease-out);
  }
  /* Rows of one list, not boxes in a box; the sign in front says which one is a problem. */
  .others > :global(.notice) {
    --surface: transparent; --edge: transparent; border-radius: 0;
    padding-inline: calc(var(--space-4) - var(--stroke)) calc(var(--space-3) - var(--stroke)); /* on the edges of the first one, which has no box around it */
  }
  .others > :global(.notice + .notice) { border-top: 1px solid var(--line); }
  @keyframes open { from { opacity: 0; transform: translateY(-0.25rem); } }
  .strips:has(:global([aria-expanded='true']:focus-visible)) > .others { animation: none; } /* opened by a key, it is simply there */
</style>
