<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { prefersReducedMotion } from 'svelte/motion';
  import { fade } from 'svelte/transition';
  import { hex } from './color';
  import { listen } from './controller';
  import { openScene, type Host } from './host';
  import { Keeper } from './keeper';
  import { paintStill } from './still';
  import type { Look, Memory, RGB, SceneGame, SceneNews } from './types';

  interface Props {
    game: SceneGame;
    /** Base and accent of the theme, as `#rrggbb`. A `var()` would go stale when the theme changes, so it is not read. */
    bg: string;
    accent: string;
    /** Every text colour that may stand on the scene without a panel, as `#rrggbb`. The faintest one sets how strong the scene gets. */
    ink: readonly string[];
    /** Light mode. */
    day: boolean;
    /** Up to two main colours of the art on show, from `measureArt`. */
    hues?: RGB[] | null;
    /** How close pity is to soft pity, 0 to 1. */
    heat?: number;
    /** Quiets the scene on pages full of text, 0 to 1. */
    dim?: number;
    /** False gives one still picture. So does the system's wish for reduced motion, whatever is asked for here. */
    motion?: boolean;
  }
  let { game, bg, accent, ink, day, hues = null, heat = 0, dim = 0, motion = true }: Props = $props();

  const MEMORY = 'wishtory.scene.level';
  const FADE = 700;
  const moves = $derived(motion && !prefersReducedMotion.current);
  /** Counts the canvases. */
  let round = $state(0);
  let live = $state(false);
  let arrived = $state(false);
  /** The scene has faded in completely. Until then the still picture lies under it, so nothing empty ever shows. */
  const covered = $derived(live && (arrived || !moves));
  let canvas = $state<HTMLCanvasElement>();
  let host: Host | null = null;

  const unit = (v: number) => (Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : 0);
  const colour = (c: string, otherwise: string) => hex(c) ?? hex(otherwise)!;
  const look = $derived<Look>({
    game,
    day,
    motion: moves,
    heat: unit(heat),
    dim: unit(dim),
    bg: colour(bg, day ? '#e6eaf0' : '#0d1015'),
    accent: colour(accent, day ? '#1f5fd0' : '#5aa2ff'),
    ink: ink.map((c) => colour(c, day ? '#4a5462' : '#a3acba')),
    hues: hues?.length ? hues.slice(0, 2).map((h) => [h[0], h[1], h[2]]) : null
  });

  const keeper = new Keeper({
    live: (on) => {
      live = on;
      arrived = false;
    },
    close: () => {
      host?.destroy();
      host = null;
    },
    open: () => round++
  });
  function hear(news: SceneNews) {
    if (news.kind === 'level') remember(news);
    else keeper.hear(news.kind);
  }

  function remember({ level, wait }: Memory) {
    try {
      localStorage.setItem(MEMORY, `${level} ${wait}`);
    } catch {
      /* it is then found out again next time */
    }
  }
  function remembered(): Memory | null {
    try {
      const [level, wait] = (localStorage.getItem(MEMORY) ?? '').split(' ').map(Number);
      return level >= 0 && wait > 0 ? { level, wait } : null;
    } catch {
      return null;
    }
  }

  /** The size in real pixels, and how many of them make a sixteenth of the root font size, by which the whole interface grows. */
  function room(at: HTMLElement, exact?: ResizeObserverSize): [number, number, number] {
    const dpr = devicePixelRatio || 1,
      rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
    // The exact size saves the browser from scaling the canvas by a pixel. Some views report it in CSS pixels; then it is no use.
    const pick = (css: number, device?: number) => (device && Math.abs(device - css * dpr) < 2 ? device : Math.round(css * dpr));
    return [pick(at.clientWidth, exact?.inlineSize), pick(at.clientHeight, exact?.blockSize), (dpr * rem) / 16];
  }

  /** The still picture, redrawn when the window changes. */
  function still(look: Look) {
    return (at: HTMLCanvasElement) => {
      let raf = 0;
      const paint = () => {
        raf = 0;
        paintStill(at, look, ...room(at));
      };
      paint();
      const later = () => (raf ||= requestAnimationFrame(paint));
      addEventListener('resize', later);
      return () => {
        removeEventListener('resize', later);
        cancelAnimationFrame(raf);
      };
    };
  }
  /** Keeps the picture before as it is while the next one fades in over it. Two half-faded pictures would let the page shine through. */
  const stay = (_: Element, { duration }: { duration: number }) => ({ duration });

  $effect(() => {
    const now = look; // read even while there is no host, or this would never run again
    host?.call('look', now);
  });
  $effect(() => {
    void game;
    untrack(() => keeper.retry());
  });

  $effect(() => {
    const at = canvas;
    if (!at) return;
    let gone = false,
      sizes: ResizeObserver | undefined,
      density: MediaQueryList | undefined;
    let stop = () => {};
    void openScene(at, untrack(remembered), hear, () => gone).then((h) => {
      if (gone) return h?.destroy();
      if (!h) return;
      host = h;
      h.call('look', look);
      h.call('shown', document.visibilityState !== 'hidden');
      h.call('focus', document.hasFocus());
      const measure = (exact?: ResizeObserverSize) => h.call('size', ...room(at, exact));
      sizes = new ResizeObserver(([e]) => measure(e.devicePixelContentBoxSize?.[0]));
      try {
        sizes.observe(at, { box: 'device-pixel-content-box' });
      } catch {
        sizes.observe(at);
      }
      // Moving to a denser display changes neither box where the exact one is unknown.
      const watch = () => {
        density?.removeEventListener('change', watch);
        if (density) measure();
        density = matchMedia(`(resolution: ${devicePixelRatio}dppx)`);
        density.addEventListener('change', watch);
      };
      watch();
      stop = () => density?.removeEventListener('change', watch);
    });
    return () => {
      gone = true;
      stop();
      sizes?.disconnect();
      host?.destroy();
      host = null;
      live = arrived = false;
    };
  });

  onMount(() => {
    const shown = () => host?.call('shown', document.visibilityState !== 'hidden');
    const front = () => host?.call('focus', document.hasFocus());
    const lean = (e: PointerEvent) => {
      if (moves) host?.call('pointer', (e.clientX / innerWidth) * 2 - 1, 1 - (e.clientY / innerHeight) * 2);
    };
    document.addEventListener('visibilitychange', shown);
    addEventListener('focus', front);
    addEventListener('blur', front);
    addEventListener('pointermove', lean, { passive: true });
    const mute = listen((call) => host?.call(...call));
    return () => {
      document.removeEventListener('visibilitychange', shown);
      removeEventListener('focus', front);
      removeEventListener('blur', front);
      removeEventListener('pointermove', lean);
      mute();
      keeper.stop();
    };
  });
</script>

<!-- The base colour lies under everything: a browser empties a lost canvas one picture before it says so. -->
<div class="backdrop" aria-hidden="true" style:background-color={bg}>
  {#if !covered}
    {#key look}
      <canvas {@attach still(look)} in:fade={{ duration: moves ? FADE : 0 }} out:stay={{ duration: moves ? FADE : 0 }}></canvas>
    {/key}
  {/if}
  {#key round}
    <canvas class="scene" class:live class:instant={!moves} bind:this={canvas} ontransitionend={() => (arrived = live)}></canvas>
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
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  /* Fades in only. When its context is lost there is nothing left to fade, and the still picture is already there. */
  .scene {
    opacity: 0;
  }
  .scene.live {
    opacity: 1;
    transition: opacity 0.7s ease;
  }
  .scene.instant {
    transition: none;
  }
</style>
