<script lang="ts">
  import { APP_PAGES, GAME_PAGES, isGamePage, PAGE_LABEL, type PageId } from '../lib/domain/pages';
  import { refresh, session } from '../lib/state';
  import { Button, Tabs } from '../lib/ui';
  import AccountMenu from './AccountMenu.svelte';
  import { appNotes } from './notes.svelte';

  /** The id of the element that shows the page. */
  let { controls }: { controls: string } = $props();

  const inGame = $derived(isGamePage(session.page));
  const title = $derived(inGame ? session.info.name : 'Wishtory');
  const notes = $derived(appNotes());
  const tabs = $derived((inGame ? GAME_PAGES : APP_PAGES).map((id: PageId) => ({ id, label: PAGE_LABEL[id], note: notes[id] })));
</script>

<header>
  <h1>{title}</h1>
  <Tabs label="Pages of {title}" {tabs} {controls} selected={session.page} onselect={(page) => session.openPage(page)} />
  <span class="space"></span>
  {#if inGame}
    <AccountMenu />
    <Button kind="primary" busy={refresh.running} title="Read new pulls from {session.info.short} (Ctrl+R)" onclick={() => refresh.start()}>
      {refresh.running ? 'Refreshing' : 'Refresh'}
    </Button>
  {/if}
</header>

<style>
  /* The fade keeps the bar readable over the brightest part of the backdrop without drawing a box. */
  header { position: relative; display: flex; align-items: center; gap: 26px; height: 72px; padding: 0 var(--gutter); }
  header::before {
    content: ''; position: absolute; inset: 0 0 -56px; z-index: -1; pointer-events: none;
    background: linear-gradient(color-mix(in srgb, var(--bg) 80%, transparent) 30%, color-mix(in srgb, var(--bg) 45%, transparent) 65%, transparent);
  }
  h1 { white-space: nowrap; }
  .space { flex: 1; }
  @media (max-width: 1100px) {
    header { gap: 18px; }
    h1 { font-size: 21px; }
  }
</style>
