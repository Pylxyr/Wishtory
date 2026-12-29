<script lang="ts">
  // What a face stands on, on the wall and on the stage: gold for a 5★, purple for a 4★, and lit as far as its copies have raised it.
  // From afar a wall says so where the pulls went. It is one line for a whole row: each part runs on to the next one.
  import type { CopyLevel } from '../../lib/domain/games';

  let { rank, label }: { rank: number; /** null for a Bangboo, which copies do not raise. */ label: Pick<CopyLevel, 'level' | 'most'> | null } = $props();
</script>

<span class={['ledge', { five: rank === 5 }]}>{#if label?.level}<span class="lit" style:--level={label.level} style:--most={label.most}></span>{/if}</span>

<style>
  .ledge { --rank: var(--purple); position: relative; display: block; height: var(--ledge, 0.25rem); }
  .five { --rank: var(--gold-bright); }
  .ledge::before { content: ''; position: absolute; inset: 0 calc(-1 * var(--on, 0px)) 0 0; border-top: 2px solid var(--rank); }
  .lit {
    position: absolute; inset: 0 auto 0 0; width: calc(100% * var(--level) / var(--most)); background: var(--rank);
    mask: linear-gradient(to right, #000 calc(100% - 2px), transparent 0) 0 0 / calc(100% / var(--level)) 100%;
  }
  /* Contrast themes take every surface away. */
  @media (forced-colors: active) { .ledge { forced-color-adjust: none; } .ledge::before { border-color: CanvasText; } .lit { background: CanvasText; } }
</style>
