<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import { APP_PAGES, GAME_PAGES, isGamePage, PAGE_LABEL, type PageId } from '../lib/domain/pages';
  import { refresh, session } from '../lib/state';
  import { Button, Tabs, tip } from '../lib/ui';
  import AccountMenu from './AccountMenu.svelte';
  import { appNotes } from './notes.svelte';

  /** The id of the element that shows the page. */
  let { controls }: { controls: string } = $props();

  /** Beside the tabs and a long account name there is only room for the short name of the game. */
  const short = new MediaQuery('max-width: 1103.98px');
  const inGame = $derived(isGamePage(session.page));
  const title = $derived(!inGame ? 'Wishtory' : short.current ? session.info.short : session.info.name);
  const notes = $derived(appNotes());
  const tabs = $derived((inGame ? GAME_PAGES : APP_PAGES).map((id: PageId) => ({ id, label: PAGE_LABEL[id], note: notes[id] })));
</script>

<header>
  <h1>{title}</h1>
  <div class="tabs"><Tabs label="Pages of {title}" {tabs} {controls} selected={session.page} onselect={(page) => session.openPage(page)} /></div>
  {#if inGame}
    <AccountMenu />
    <!-- The strip below the bar says how far it is; the button keeps its word, and with it its width. -->
    <Button kind="primary" busy={refresh.running} onclick={() => refresh.start()} {@attach tip(`Read new pulls from ${session.info.short}`, { keys: 'Ctrl+R' })}>Refresh</Button>
  {/if}
</header>

<style>
  header {
    --row: 4.5rem; --tab-gap: var(--space-5);
    position: relative; display: flex; flex-wrap: wrap; align-items: center; align-content: center; gap: 0 var(--space-5); min-height: var(--row); padding: 0 var(--gutter);
  }
  /* The fade keeps the bar readable over the brightest part of the backdrop without drawing a box. */
  header::before {
    content: ''; position: absolute; inset: 0 0 -3.5rem; z-index: -1; pointer-events: none;
    background: linear-gradient(color-mix(in srgb, var(--bg) 80%, transparent) 30%, color-mix(in srgb, var(--bg) 45%, transparent) 65%, transparent);
  }
  h1, .tabs { align-self: baseline; } /* on one line, whatever the display face */
  h1 { top: 0; white-space: nowrap; }
  @media (max-width: 1279.98px) {
    header { --tab-gap: var(--space-4); column-gap: var(--space-4); }
    h1 { font-size: var(--size-h3); }
  }
  /* The tabs get a row of their own. */
  @media (max-width: 899.98px) {
    header { --row: 3.5rem; }
    .tabs { order: 1; flex-basis: 100%; }
    h1 { line-height: var(--row); }
  }
  @media (max-height: 699.98px) { header { --row: 3.5rem; } }
</style>
