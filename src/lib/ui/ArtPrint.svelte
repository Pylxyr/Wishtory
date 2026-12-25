<script lang="ts">
  import { leans } from '../motion/lean.svelte';
  import { theme } from '../state/theme.svelte';
  import { ACROSS, dotsOf } from './halftone';

  // A small picture as a large print behind itself, as wide as its place.
  interface Props { /** From `sample`. */ pixels: Uint8ClampedArray }
  let { pixels }: Props = $props();

  /** It leans less than what stands in front of it, so that it lies farther away. */
  const lean = leans(-5, '-50%');
  /** While the size of the window changes the print is stretched, and drawn again when that is over. */
  const SETTLED = 150;
  let canvas: HTMLCanvasElement, clientWidth = $state(0), drawn = 0;
  const dots = $derived(dotsOf(pixels, ACROSS, theme.dark));

  $effect(() => {
    const wide = Math.round(clientWidth * devicePixelRatio), all = dots;
    if (!wide) return;
    const draw = () => {
      canvas.width = canvas.height = wide;
      const ink = canvas.getContext('2d');
      if (!ink) return;
      ink.scale(wide / ACROSS, wide / ACROSS);
      for (const { x, y, r, color } of all) {
        ink.fillStyle = color;
        ink.beginPath();
        ink.arc(x, y, r, 0, 2 * Math.PI);
        ink.fill();
      }
    };
    if (!drawn++) { draw(); return; }
    const timer = setTimeout(draw, SETTLED);
    return () => clearTimeout(timer);
  });
</script>

<canvas bind:this={canvas} bind:clientWidth {@attach lean}></canvas>

<style>
  canvas {
    position: absolute; left: 50%; bottom: 0; width: min(100cqw + 2 * var(--reach, 0px), 100cqh); aspect-ratio: 1; opacity: 0.5;
    translate: -50%;
  }
</style>
