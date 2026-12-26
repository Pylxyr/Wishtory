<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import { GAMES, INFO } from '../lib/domain/games';
  import { APP_PAGES, GAME_PAGES, isGamePage, PAGE_LABEL, type PageId } from '../lib/domain/pages';
  import { refresh, session } from '../lib/state';
  import { Tabs } from '../lib/ui';
  import AccountMenu from './AccountMenu.svelte';
  import { appNotes } from './notes.svelte';
  import RefreshPlace from './RefreshPlace.svelte';

  /** The id of the element that shows the page. */
  let { controls }: { controls: string } = $props();

  /** Beside the tabs and a long account name there is only room for the short name of the game. */
  const short = new MediaQuery('max-width: 1103.98px');
  const inGame = $derived(isGamePage(session.page));
  const called = (info: (typeof INFO)[keyof typeof INFO]) => (short.current ? info.short : info.name);
  const title = $derived(inGame ? called(session.info) : 'Wishtory');
  const notes = $derived(appNotes());
  /** Says how much of the window it takes, for what lies over the page and must leave it free. */
  function measured(node: HTMLElement) {
    const { style } = document.documentElement;
    const size = new ResizeObserver(() => style.setProperty('--bar-height', `${node.offsetHeight}px`));
    size.observe(node);
    return () => { size.disconnect(); style.removeProperty('--bar-height'); };
  }
  const tabs = $derived((inGame ? GAME_PAGES : APP_PAGES).map((id: PageId) => ({ id, label: PAGE_LABEL[id], note: notes[id] })));
</script>

<header {@attach measured}>
  <!-- The names of all three games take their room, each in its own face, so that nothing beside them moves from game to game. -->
  <div class="title">
    {#each GAMES as game (game)}<span data-game={game} aria-hidden="true">{called(INFO[game])}</span>{/each}
    <h1>{title}</h1>
  </div>
  <div class="tabs"><Tabs label="Pages of {title}" {tabs} {controls} selected={session.page} onselect={(page) => session.openPage(page)} /></div>
  {#if inGame}<AccountMenu />{/if}
  <!-- On the app's own pages only while one runs, which can always be stopped. -->
  {#if inGame || refresh.running}<RefreshPlace />{/if}
</header>

<style>
  header {
    --row: 4.5rem; --tab-gap: var(--space-5);
    position: relative; display: flex; flex-wrap: wrap; align-items: baseline; align-content: center; gap: 0 var(--space-5); min-height: var(--row); padding: 0 var(--gutter);
  }
  /* The fade keeps the bar readable over the brightest part of the backdrop without drawing a box. */
  header::before {
    content: ''; position: absolute; inset: 0 0 -3.5rem; z-index: -1; pointer-events: none;
    background: linear-gradient(color-mix(in srgb, var(--bg) 80%, transparent) 30%, color-mix(in srgb, var(--bg) 45%, transparent) 65%, transparent);
  }
  .title { display: grid; justify-items: start; }
  .title > * { grid-area: 1 / 1; align-self: baseline; top: 0; white-space: nowrap; font: var(--display-weight) var(--size-h2) / 1.2 var(--font-display); } /* everything here stands on one line, whatever the display face */
  .title > span { visibility: hidden; }
  @media (max-width: 1279.98px) {
    header { --tab-gap: var(--space-4); column-gap: var(--space-4); }
    .title > * { font-size: var(--size-h3); }
  }
  /* The tabs get a row of their own. */
  @media (max-width: 899.98px) {
    header { --row: 3.5rem; }
    .tabs { order: 1; flex-basis: 100%; }
    .title { grid-template-rows: var(--row); } /* three faces on one baseline would make it higher than the row */
    .title > * { line-height: var(--row); }
  }
  @media (max-height: 699.98px) { header { --row: 3.5rem; } }
</style>
