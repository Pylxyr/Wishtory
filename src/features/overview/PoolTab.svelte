<script lang="ts">
  // One pool in the strip: how far, whether the next 5★ is guaranteed, who is on and for how long.
  import type { PoolPity } from '../../lib/backend/types.gen';
  import { counterOf } from '../../lib/domain/dial';
  import { guaranteeWords } from '../../lib/domain/outcome';
  import { alwaysOpen, type Stage } from '../../lib/domain/stage';
  import { catalog, clock, session } from '../../lib/state';
  import { ItemIcon, MiniDial, Skeleton } from '../../lib/ui';
  import { shortPool, timeLeft } from './words';

  interface Props {
    label: string; stage: Stage;
    /** null while it is loading and for somebody without saved pulls. */
    pity: PoolPity | null;
    loading: boolean;
  }
  let { label, stage, pity, loading }: Props = $props();
  const words = $derived(pity && guaranteeWords(session.game, pity));
  const when = $derived(stage.ends !== null ? timeLeft(stage.ends - clock.now) : alwaysOpen(stage.pool) ? 'Always open' : catalog.running ? 'No banner now' : null);
</script>

{#if pity}<MiniDial {...counterOf(pity)} hard={pity.hard_pity} soft={pity.soft_pity} size={3} />
{:else if loading}<span class="dial"><Skeleton height="100%" /></span>{/if}
<span class="words">
  <b>{shortPool(label)}</b>
  <span class="facts">
    {#if words}<span class={words.tone || 'plain'}>{words.short}</span>{/if}
    {#if when}<span class={['when', { also: words }]}>{when}</span>{/if}
  </span>
</span>
{#if stage.featured.length}
  <span class="faces">
    {#each stage.featured as { id } (id)}<ItemIcon {id} name={catalog.itemById(id)?.name ?? ''} rank={5} size={2} alone />{/each}
  </span>
{/if}

<style>
  .dial { flex: none; width: 3rem; height: 3rem; }
  .words { display: grid; gap: 0.125rem; color: var(--text); line-height: 1.25; }
  .facts { display: flex; flex-wrap: wrap; column-gap: var(--space-3); font-size: var(--size-small); }
  .gold { font-weight: 600; }
  .when { color: var(--muted); }
  .faces { display: flex; gap: var(--space-1); }
</style>
