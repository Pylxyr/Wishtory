<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { fade } from 'svelte/transition';
  import { DEFAULT_INK, hex } from './color';
  import { listen } from './controller';
  import { readColor } from './css-color';
  import { openScene, type Host } from './host';
  import { stillPicture } from './still';
  import type { Look, RGB, SceneGame, SceneNews } from './types';

  interface Props {
    game: SceneGame;
    /** Base and accent of the theme, as any CSS colour. */
    bg: string;
    accent: string;
    /** Light mode. */
    day: boolean;
    /** Up to two main colours of the art on show, from `measureArt`. */
    hues?: RGB[] | null;
    /** How close pity is to soft pity, 0 to 1. */
    heat?: number;
    /** Quiets the scene on pages full of text, 0 to 1. */
    dim?: number;
    /** False gives one still picture. */
    motion?: boolean;
    /** The faintest text colour that sits straight on the scene; its contrast sets the brightness limit. */
    ink?: string;
  }
  let { game, bg, accent, day, hues = null, heat = 0, dim = 0, motion = true, ink }: Props = $props();

  const LEVEL = 'wishtory.scene.level';
  /** A canvas that was handed to a worker or lost for good cannot be used again, so each new start gets a new one. */
  let round = $state(0);
  let live = $state(false);
  let canvas = $state<HTMLCanvasElement>();
  let probe = $state<HTMLElement>();
  let host: Host | null = null;
  let rounds = 0;
  let revive: ReturnType<typeof setTimeout> | undefined;

  const unit = (v: number) => (Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : 0);
  const look = $derived.by((): Look | null => {
    if (!probe) return null;
    const faint = DEFAULT_INK[day ? 'day' : 'night'][game];
    return {
      game,
      day,
      motion,
      heat: unit(heat),
      dim: unit(dim),
      bg: readColor(bg, probe, day ? [0.9, 0.91, 0.95] : [0.05, 0.06, 0.1]),
      accent: readColor(accent, probe, [0.5, 0.6, 0.9]),
      ink: ink ? readColor(ink, probe, hex(faint)!) : hex(faint)!,
      hues: hues?.length ? hues.slice(0, 2).map((h) => [h[0], h[1], h[2]]) : null
    };
  });
  const still = $derived(look && stillPicture(look));

  $effect(() => {
    if (look) host?.call('look', look);
  });

  function hear(news: SceneNews) {
    if (news.kind === 'drawn') {
      clearTimeout(revive);
      live = true;
    } else if (news.kind === 'level') {
      try {
        localStorage.setItem(LEVEL, String(news.level));
      } catch {
        /* it is then found out again next time */
      }
    } else if (news.kind === 'lost') {
      live = false;
      // The browser normally gives the context back within a moment. If not, start over on a new canvas.
      clearTimeout(revive);
      revive = setTimeout(again, 4000);
    } else {
      live = false;
      again();
    }
  }

  function again() {
    clearTimeout(revive);
    host?.destroy();
    host = null;
    if (rounds < 3) {
      rounds++;
      round++;
    }
  }

  function measure(box: HTMLElement, exact?: ResizeObserverSize) {
    const dpr = devicePixelRatio || 1;
    // The exact size saves the browser from scaling the canvas by a pixel. Some views report it in CSS pixels; then it is no use.
    const pick = (css: number, device?: number) => (device && Math.abs(device - css * dpr) < 2 ? device : Math.round(css * dpr));
    host?.call('size', pick(box.clientWidth, exact?.inlineSize), pick(box.clientHeight, exact?.blockSize), dpr);
  }

  function remembered() {
    try {
      return Number(localStorage.getItem(LEVEL)) || 0;
    } catch {
      return 0;
    }
  }

  $effect(() => {
    const at = canvas;
    if (!at) return;
    let gone = false,
      sizes: ResizeObserver | undefined;
    void openScene(at, untrack(remembered), hear, () => gone).then((h) => {
      if (gone) return h?.destroy();
      if (!h) return;
      host = h;
      if (look) h.call('look', look);
      h.call('shown', document.visibilityState !== 'hidden');
      sizes = new ResizeObserver(([e]) => measure(at, e.devicePixelContentBoxSize?.[0]));
      try {
        sizes.observe(at, { box: 'device-pixel-content-box' });
      } catch {
        sizes.observe(at);
      }
    });
    return () => {
      gone = true;
      sizes?.disconnect();
      host?.destroy();
      host = null;
      live = false;
    };
  });

  onMount(() => {
    const shown = () => host?.call('shown', document.visibilityState !== 'hidden');
    const lean = (e: PointerEvent) => {
      if (motion) host?.call('pointer', (e.clientX / innerWidth) * 2 - 1, 1 - (e.clientY / innerHeight) * 2);
    };
    document.addEventListener('visibilitychange', shown);
    addEventListener('pointermove', lean, { passive: true });
    const mute = listen((call) => host?.call(...call));
    return () => {
      document.removeEventListener('visibilitychange', shown);
      removeEventListener('pointermove', lean);
      mute();
      clearTimeout(revive);
    };
  });
</script>

<div class="backdrop" aria-hidden="true">
  <i bind:this={probe} hidden></i>
  {#if still && !live}
    {#key still}
      <div class="still" style={still} transition:fade={{ duration: motion ? 700 : 0 }}></div>
    {/key}
  {/if}
  {#key round}
    <canvas bind:this={canvas} class:live class:instant={!motion}></canvas>
  {/key}
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: -1;
    overflow: hidden;
    pointer-events: none;
    contain: strict;
  }
  .still,
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  canvas {
    opacity: 0;
    transition: opacity 0.7s ease;
  }
  canvas.live {
    opacity: 1;
  }
  canvas.instant {
    transition: none;
  }
</style>
