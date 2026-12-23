<script lang="ts">
  import type { GameId } from '../backend/types.gen';

  // A stand-in: a still gradient with the props of the live backdrop, which replaces this file.
  interface Props {
    game: GameId;
    /** Base and accent colour of the look in use, "#rrggbb". */
    bg: string; accent: string;
    /** Whether the look is a light one. */
    day: boolean;
    /** The colours of the art on stage, each as red, green and blue from 0 to 1; null for the game's own light. */
    hues: readonly (readonly [number, number, number])[] | null;
    /** 0 to 1: how much gold is in the light. */
    heat: number;
    /** 0 to 1: how far the scene steps back behind a page of panels. */
    dim: number;
    /** false holds a still picture. */
    motion: boolean;
    /** Every text colour besides the main one that stands straight on the scene, "#rrggbb"; they decide how bright it may get. */
    ink: readonly string[];
  }
  let { bg, accent, hues, heat, dim }: Props = $props();
  const css = (hue: readonly number[] | undefined) => (hue ? `rgb(${hue.map((v) => Math.round(v * 255)).join(' ')})` : accent);
</script>

<div class="backdrop" aria-hidden="true" style:background-color={bg}>
  <div style:opacity={(1 - dim) * (0.22 + heat * 0.2)} style:--one={css(hues?.[0])} style:--two={css(hues?.[1])}></div>
</div>

<style>
  .backdrop, .backdrop div { position: fixed; inset: 0; z-index: -1; }
  .backdrop div { background: radial-gradient(60% 70% at 80% 100%, var(--one), transparent), radial-gradient(50% 60% at 20% 0%, var(--two), transparent); }
</style>
