<script lang="ts">
  import { app } from '../lib/state.svelte';
  import { seq } from '../lib/motion';

  // A quiet decoration behind the page, drawn at a few percent so each game feels like its own place
  // without getting in the way of the numbers. One <canvas> and one animation loop, whatever the game:
  //   Genshin Impact  - sparkles that drift up and twinkle
  //   Honkai: Star Rail - a field of stars, a few brighter ones, and a meteor now and then
  //   Zenless Zone Zero - a rolling scan band
  // The loop stops when the window is hidden, when animations are off and under reduced motion; the
  // canvas then holds one still frame. The backdrop never takes a click.
  let canvas: HTMLCanvasElement;
  let w = 0, h = 0, dpr = 1;
  let raf = 0;

  type P = { x: number; y: number; s: number; v: number; ph: number; big: boolean };
  const field = (n: number, seed: number): P[] => {
    const r = seq(seed);
    return Array.from({ length: n }, () => ({ x: r(), y: r(), s: 1 + 2.5 * r(), v: 0.004 + 0.012 * r(), ph: 6.28 * r(), big: r() > 0.85 }));
  };
  const sparkles = field(26, 7), stars = field(90, 41);
  let meteor = { t: -1, x: 0, y: 0 };

  const colour = (name: string, fallback: string) =>
    getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;

  function still() {
    return document.documentElement.dataset.motion === 'off' || matchMedia('(prefers-reduced-motion: reduce)').matches;
  }

  function draw(t: number) {
    if (!canvas) return;
    const c = canvas.getContext('2d');
    if (!c) return;
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.clearRect(0, 0, w, h);
    const sec = t / 1000;
    if (app.game === 'genshin') {
      c.fillStyle = colour('--gold', '#e6c36a');
      for (const p of sparkles) {
        const y = (((p.y - p.v * sec * 0.6) % 1) + 1) % 1;
        const a = (0.15 + 0.2 * (0.5 + 0.5 * Math.sin(sec * 1.4 + p.ph))) * (p.big ? 1.4 : 1);
        const r = (p.big ? 7 : 2.4) * p.s * 0.5;
        const x = w * (0.25 + 0.75 * p.x), yy = h * y;
        c.globalAlpha = a;
        c.beginPath();
        c.moveTo(x, yy - r * 2); c.quadraticCurveTo(x, yy, x + r * 2, yy);
        c.quadraticCurveTo(x, yy, x, yy + r * 2); c.quadraticCurveTo(x, yy, x - r * 2, yy);
        c.quadraticCurveTo(x, yy, x, yy - r * 2); c.fill();
      }
    } else if (app.game === 'star_rail') {
      c.fillStyle = colour('--text', '#fff');
      for (const p of stars) {
        c.globalAlpha = (p.big ? 0.5 : 0.22) * (0.6 + 0.4 * Math.sin(sec * 0.9 + p.ph));
        const s = p.big ? 2.4 : 1.4;
        c.fillRect(p.x * w, p.y * h, s, s);
      }
      if (meteor.t < 0 && Math.random() < 0.002) meteor = { t: sec, x: w * (0.6 + 0.4 * Math.random()), y: h * 0.3 * Math.random() };
      if (meteor.t >= 0) {
        const k = (sec - meteor.t) / 1.2;
        if (k > 1) meteor.t = -1;
        else {
          const x = meteor.x - k * 260, y = meteor.y + k * 90;
          const g = c.createLinearGradient(x, y, x + 110, y - 38);
          g.addColorStop(0, colour('--accent', '#8fb6ff')); g.addColorStop(1, 'transparent');
          c.globalAlpha = 0.5 * (1 - k); c.strokeStyle = g; c.lineWidth = 1.5;
          c.beginPath(); c.moveTo(x, y); c.lineTo(x + 110, y - 38); c.stroke();
        }
      }
    } else {
      const y = ((sec * 0.08) % 1.3 - 0.15) * h;
      const g = c.createLinearGradient(0, y - 80, 0, y + 80);
      g.addColorStop(0, 'transparent'); g.addColorStop(0.5, colour('--accent', '#d6ff3f')); g.addColorStop(1, 'transparent');
      c.globalAlpha = 0.07; c.fillStyle = g; c.fillRect(0, y - 80, w, 160);
    }
    c.globalAlpha = 1;
  }

  function loop(t: number) {
    draw(t);
    raf = requestAnimationFrame(loop);
  }
  function stop() { cancelAnimationFrame(raf); raf = 0; }
  function start() {
    stop();
    if (!canvas) return;
    if (still() || document.hidden) { draw(2000); return; }
    raf = requestAnimationFrame(loop);
  }
  function size() {
    if (!canvas) return;
    dpr = Math.min(2, window.devicePixelRatio || 1);
    w = canvas.clientWidth; h = canvas.clientHeight;
    canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr);
    start();
  }

  $effect(() => {
    // restart whenever the game changes, so the new game's colours and shapes are drawn at once
    void app.game;
    size();
    const ro = new ResizeObserver(size);
    ro.observe(canvas);
    const vis = () => start();
    document.addEventListener('visibilitychange', vis);
    const mo = new MutationObserver(vis);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-motion', 'data-theme', 'data-paused'] });
    return () => { stop(); ro.disconnect(); mo.disconnect(); document.removeEventListener('visibilitychange', vis); };
  });
</script>

<div class="backdrop" aria-hidden="true">
  <div class="tex"></div>
  <canvas bind:this={canvas}></canvas>
</div>
