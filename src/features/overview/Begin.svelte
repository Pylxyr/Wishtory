<script lang="ts">
  // Stands where the dial will be, for somebody without a saved pull: what this page will show, and every way to begin.
  import { refresh, session } from '../../lib/state';
  import { Button, Ranked } from '../../lib/ui';
  import { carryFocus } from '../../lib/ui/hand-on';

  const { short, wish, r5, howTo } = $derived(session.info);
  const inGame = $derived(`In ${short}, ${howTo[0].toLowerCase()}${howTo.slice(1)}`);
  const bring = () => carryFocus(() => session.openPage('transfer'));
</script>

<div class="begin">
  <h2><Ranked text={session.account ? `${session.accountName} has no saved pulls yet` : `See how close your next ${r5} is`} /></h2>
  <p>Wishtory reads your {wish} history from {short} on this PC, keeps it, and shows how far you are on every banner.</p>
  <ol>
    <li>{inGame}</li>
    <li>Come back here and refresh.</li>
  </ol>
  <div class="ways">
    <Button kind="primary" busy={refresh.running} onclick={() => refresh.start()}>Refresh from {short}</Button>
    <Button icon="link" onclick={() => refresh.openLink()}>Use a history link</Button>
  </div>
  <p class="other muted">Already have your pulls somewhere?
    <button type="button" onclick={bring}>Import a file</button> or
    <button type="button" onclick={bring}>restore a cloud backup</button>.</p>
</div>

<style>
  .begin { display: grid; align-content: safe center; justify-items: start; gap: var(--space-4); height: 100%; max-width: 30rem; }
  h2 { font-size: var(--size-h1); }
  ol { display: grid; gap: var(--space-2); counter-reset: step; }
  li { counter-increment: step; display: grid; grid-template-columns: 1.75rem 1fr; align-items: baseline; }
  li::before { content: counter(step); font: var(--display-weight) var(--size-h3) / 1 var(--font-display); color: var(--gold); }
  .ways { display: flex; flex-wrap: wrap; gap: var(--space-3); }
  @container style(--under: 1) { .begin { justify-self: center; } } /* under the art, as the dial would be */
  /* Low, but not narrow: everything stays in sight. */
  @container stage (height < 27rem) {
    .begin { gap: var(--space-2); font-size: var(--size-small); }
    h2 { font-size: var(--size-h2); }
    ol { gap: 0; }
    .ways { --control-height: var(--control-height-small); gap: var(--space-2); }
  }
  .other button { font-weight: 500; color: var(--text); text-decoration: underline; text-underline-offset: 0.2em; }
</style>
