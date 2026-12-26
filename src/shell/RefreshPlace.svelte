<script lang="ts">
  // Refresh, and while one runs, in the same place: how far it is and the way to stop it. That grows to the left into the room
  // the bar has free there, so nothing beside it moves. Where that is too little for the words, the number stands alone.
  import { groupDigits } from '../lib/domain/format';
  import { INFO, shortPool } from '../lib/domain/games';
  import { isGamePage } from '../lib/domain/pages';
  import { refresh, session } from '../lib/state';
  import { Button, Icon, tip } from '../lib/ui';

  const now = $derived(refresh.state.phase === 'running' ? refresh.state : null);
  /** Named where it is not the game on screen. */
  const of = $derived(now && (now.game !== session.game || !isGamePage(session.page)) ? `${INFO[now.game].short}: ` : '');

  /** Shows the words whole, on two lines at most, or not at all. Asked again whenever they or the room for them change. */
  function whole(reading: HTMLElement) {
    const look = () => {
      delete reading.dataset.short;
      const words = reading.querySelector<HTMLElement>('.grown');
      if (words && (words.scrollWidth > words.clientWidth || words.offsetHeight > reading.offsetHeight)) reading.dataset.short = '';
    };
    const size = new ResizeObserver(look);
    size.observe(reading);
    $effect(() => { void [now, of]; look(); });
    return () => size.disconnect();
  }
</script>

<div class="place">
  <!-- Always there, so that a screen reader hears what comes into it. The number is shown, and not read out every time. -->
  <div class="reading" aria-live="polite" {@attach whole}>
    {#if now}
      <span class="grown" {@attach tip(of + now.message)}>
        <span class="turning"><Icon name="refresh" size={1} /></span>
        <span class="wide">{of}{now.cancelling ? 'Stopping…' : now.progress ? `${shortPool(now.progress.pool_label)}, ` : now.message}</span>
        {#if now.progress && !now.cancelling}<span aria-live="off"><b>{groupDigits(now.progress.pulls)}</b><span class="wide">{' read'}</span></span>{/if}
      </span>
    {/if}
  </div>
  <!-- One button for both, so that it keeps the keyboard. The second click of a double click does not take back the first, and a
       key that is held down does not either. -->
  <Button kind={now ? 'plain' : 'primary'} busy={now?.cancelling}
    onclick={(e) => { if (!now) void refresh.start(); else if (e.detail < 2) void refresh.cancel(); }}
    onkeydown={(e) => { if (e.repeat && e.key === 'Enter') e.preventDefault(); }}
    {@attach !now && tip(`Read new pulls from ${session.info.short}`, { keys: 'Ctrl+R' })}>
    <!-- "Refresh" holds the width also while the other stands in its place. -->
    <span class="both">
      <span class={{ unseen: now }}>Refresh</span>
      {#if now}<span><span class="cross"><Icon name="close" size={1.25} /></span><span class="word">Cancel<span class="visually-hidden">{' refresh'}</span></span></span>{/if}
    </span>
  </Button>
</div>

<style>
  /* It takes what the bar has free, whatever it holds, so that its contents never push anything. The button and a number of five
     digits always have room, also while nothing runs. */
  .place { display: flex; flex: 1 1 0; justify-content: end; align-items: baseline; gap: var(--space-3); min-width: 12rem; }
  /* As high as two lines, whatever it holds. */
  .reading { display: flex; flex: 1 1 0; justify-content: end; align-items: center; align-self: center; min-width: 0; height: 2.25rem; color: var(--muted); font-size: var(--size-small); line-height: 1.25; text-align: right; text-wrap: balance; }
  .grown {
    min-width: 0; clip-path: inset(0);
    transition: clip-path var(--calm) var(--ease-out), opacity var(--calm) var(--ease-out);
    @starting-style { clip-path: inset(0 0 0 100%); opacity: 0; }
  }
  :global(:root.by-key) .grown { transition: none; }
  .grown span[aria-live] { white-space: nowrap; }
  b { color: var(--text); font-weight: 600; font-variant-numeric: tabular-nums; }
  .turning { display: inline-block; margin-right: var(--space-2); vertical-align: -0.15em; }
  .turning > :global(svg) { display: block; }
  :global(:root[data-motion='on']) .turning > :global(svg) { animation: turn 600ms linear infinite; }
  @keyframes turn { to { transform: rotate(1turn); } }
  .both { position: relative; }
  .both > span + span { position: absolute; inset: 0; display: flex; justify-content: center; align-items: center; }
  .unseen { visibility: hidden; }
  .cross { display: none; }
  .reading:global([data-short]) .wide { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  /* In the smallest window: the number and a cross. */
  @media (max-width: 899.98px) {
    .wide, .word { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
    .cross { display: inline-flex; }
  }
</style>
