<script lang="ts">
  // A short answer to one question, shown when somebody asks: a word to press, and a small box beside it.
  import type { Snippet } from 'svelte';
  import { place } from './place';

  interface Props {
    /** The question, as short as it can be next to what it is about. */
    ask?: string;
    children: Snippet;
  }
  let { ask = 'Why?', children }: Props = $props();
  const id = $props.id();
  let button: HTMLElement;
  let open = $state(false);
</script>

<svelte:window onresize={() => { if (open) document.getElementById(id)?.hidePopover(); }} />

<!-- An "auto" popover closes by itself with Escape or a click anywhere else, and only one is open at a time. The key must
     not also close what the question stands in. -->
<button type="button" class="ask" popovertarget={id} aria-expanded={open} aria-describedby={open ? id : undefined} bind:this={button}
  onkeydown={(e) => { if (open && e.key === 'Escape') e.stopPropagation(); }}>{ask}</button>
<span class="answer small opens" {id} popover="auto" role="note"
  onbeforetoggle={(e) => { open = e.newState === 'open'; if (open) place(e.currentTarget, button, 'below'); }}>{@render children()}</span>

<style>
  .ask { display: inline; min-height: 0; font-size: var(--size-small); font-weight: 500; text-decoration: underline; text-underline-offset: 0.2em; position: relative; }
  .ask::after { content: ''; position: absolute; inset: 50% 0 auto; height: var(--control-height-small); min-width: var(--control-height-small); transform: translateY(-50%); } /* easier to hit than the word is large */
  .answer {
    position: fixed; inset: auto; margin: 0; width: max-content; max-width: min(20rem, calc(100vw - 1rem)); padding: var(--space-3) var(--space-4); border: var(--stroke) solid var(--line); border-radius: var(--radius-control);
    background: var(--panel-2); color: var(--text); box-shadow: var(--float); font-weight: 400; text-align: left; text-wrap: pretty;
  }
</style>
