<script lang="ts">
  /** Holds the place of something that is loading, at its real size. It shows after a moment, so a quick answer never flashes it, and keeps still. */
  interface Props { /** In rem, or any CSS size. */ height?: number | string; width?: number | string; /** The place of a dial: a ring, as high as it is wide. */ ring?: boolean }
  let { height = 1.25, width = '100%', ring = false }: Props = $props();
  const css = (size: number | string) => (typeof size === 'number' ? `${size}rem` : size);
</script>

<div class={['skeleton', { ring }]} aria-hidden="true" style:height={ring ? undefined : css(height)} style:width={css(width)}></div>

<style>
  .skeleton { max-width: 100%; border-radius: var(--radius-control); background: var(--track); opacity: 0.6; animation: appear var(--calm) var(--instant) var(--ease-out) both; }
  /* A line and not a disc with a hole: for a hole that a gradient cuts, the graphics card builds a shader first, and everything waits. */
  .ring { aspect-ratio: 1; container-type: inline-size; background: none; }
  .ring::before { content: ''; display: block; height: 100cqw; border: 7cqw solid var(--track); border-radius: 50%; }
  @keyframes appear { from { opacity: 0; } }
</style>
