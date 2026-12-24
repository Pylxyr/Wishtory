<script lang="ts">
  import type { Component } from 'svelte';
  import About from './features/about/About.svelte';
  import Accounts from './features/accounts/Accounts.svelte';
  import Collection from './features/collection/Collection.svelte';
  import History from './features/history/History.svelte';
  import Insights from './features/insights/Insights.svelte';
  import Overview from './features/overview/Overview.svelte';
  import LinkDialog from './features/refresh/LinkDialog.svelte';
  import RefreshStatus from './features/refresh/RefreshStatus.svelte';
  import Settings from './features/settings/Settings.svelte';
  import Transfer from './features/transfer/Transfer.svelte';
  import type { PageId } from './lib/domain/pages';
  import { motionOn } from './lib/motion';
  import Backdrop from './lib/scene/Backdrop.svelte';
  import { catalog, clock, copyErrorDetails, rememberScroll, scenery, session, startup, theme } from './lib/state';
  import { Button, EmptyState, Skeleton, Toasts, Tooltip } from './lib/ui';
  import LoadError from './shell/LoadError.svelte';
  import PageBar from './shell/PageBar.svelte';
  import Rail from './shell/Rail.svelte';
  import { onShortcut } from './shell/shortcuts';
  import { showWindow } from './shell/show-window';
  import UpgradeNotice from './shell/UpgradeNotice.svelte';

  const PAGES: Record<PageId, Component> = {
    overview: Overview, history: History, insights: Insights, collection: Collection, transfer: Transfer, accounts: Accounts, settings: Settings, about: About
  };
  /** `gallery` stands in for the pages on the mock, to look at the primitives by themselves; see `src/dev`. */
  let { gallery }: { gallery?: Component } = $props();
  const Page = $derived(gallery ?? PAGES[session.page]);

  $effect.pre(() => theme.paint());
  $effect(() => clock.run(startup.phase === 'ready' ? catalog.edges : []));
  void startup.run();
  // With its content, or with the outline of it when that takes longer.
  $effect(() => {
    if (startup.phase !== 'loading') return showWindow();
    const late = setTimeout(showWindow, 400);
    return () => clearTimeout(late);
  });
</script>

<svelte:window onkeydown={onShortcut} />

<Backdrop game={session.game} bg={theme.colours.bg} accent={theme.colours.accent} day={!theme.dark} hues={scenery.hues} heat={scenery.heat}
  dim={session.page === 'overview' ? 0 : 0.6} motion={motionOn()} ink={[theme.colours.muted, theme.colours.gold]} />

{#if startup.phase === 'failed'}
  <main class="failed">
    <EmptyState title="Wishtory could not start">
      {startup.error?.message}
      {#snippet actions()}
        <Button kind="primary" onclick={() => location.reload()}>Try again</Button>
        <Button kind="quiet" icon="copy" onclick={() => copyErrorDetails(startup.error)}>Copy error details</Button>
      {/snippet}
    </EmptyState>
  </main>
{:else}
  <div class="app">
    <Rail />
    <main>
      <PageBar controls="page" />
      <!-- Always there, so that a screen reader hears what is added to it. -->
      <div class="status" aria-live="polite"><RefreshStatus /><LoadError /><UpgradeNotice /></div>
      {#key session.view}
        <div class="page" id="page" role="tabpanel" tabindex="0" aria-labelledby="page-tab-{session.page}" aria-busy={startup.phase === 'loading'} {@attach rememberScroll(session.view)}>
          {#if startup.phase === 'ready'}
            <svelte:boundary onerror={(e) => console.error(e)}>
              <Page />
              {#snippet failed(problem, reset)}
                <EmptyState title="This page could not be shown">
                  Something went wrong while drawing it. Your saved history is not affected.
                  {#snippet actions()}
                    <Button kind="primary" onclick={reset}>Try again</Button>
                    <Button kind="quiet" icon="copy" onclick={() => copyErrorDetails(problem)}>Copy error details</Button>
                  {/snippet}
                </EmptyState>
              {/snippet}
            </svelte:boundary>
          {:else}<Skeleton height={20} />{/if}
        </div>
      {/key}
    </main>
  </div>
  <LinkDialog />
{/if}
<Toasts />
<Tooltip />

<style>
  .app { position: relative; display: grid; grid-template: minmax(0, 1fr) / 5rem minmax(0, 1fr); height: 100%; }
  /* The page gets exactly what is left, so `height: 100%` fills it. Only in a window lower than any real one, one that was
     zoomed in, does the page keep a height of its own and the bar scroll away. */
  main { display: grid; grid-template: max-content max-content minmax(14rem, 1fr) / minmax(0, 1fr); min-height: 0; overflow: hidden auto; }
  .status { display: grid; gap: var(--space-3); width: 100%; max-width: calc(var(--wide) + 2 * var(--gutter)); margin-inline: auto; padding: 0 var(--gutter); }
  /* `@container page (width < 50rem)`, and `cqw` and `cqh`, measure this box without its padding. */
  .page { container: page / size; min-height: 0; overflow: auto; padding: var(--space-3) var(--gutter) var(--space-5); }
  .page:focus-visible { outline-offset: -2px; }
  @media (max-width: 899.98px) { .app { grid-template-columns: 4rem minmax(0, 1fr); } }
  @media (max-height: 699.98px) { .page { padding-block: var(--space-2) var(--space-4); } }
  main.failed { position: relative; display: grid; place-content: center; height: 100%; padding: var(--gutter); }
</style>
