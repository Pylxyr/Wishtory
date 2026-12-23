import { hex } from './color';
import type { RGB } from './types';

let ctx: CanvasRenderingContext2D | null | undefined;
const seen = new Map<string, RGB>();

/** Any CSS colour, `var()` and `color-mix()` included, as the browser resolves it at `at`. */
export function readColor(css: string, at: HTMLElement, otherwise: RGB): RGB {
  const simple = hex(css);
  if (simple) return simple;
  at.style.color = '';
  at.style.color = css;
  if (!at.style.color) return otherwise;
  const computed = getComputedStyle(at).color;
  const old = seen.get(computed);
  if (old) return old;
  if (ctx === undefined) {
    const c = document.createElement('canvas');
    c.width = c.height = 1;
    ctx = c.getContext('2d', { willReadFrequently: true });
  }
  if (!ctx) return otherwise;
  ctx.fillStyle = computed;
  ctx.fillRect(0, 0, 1, 1);
  const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data;
  const rgb: RGB = [r / 255, g / 255, b / 255];
  if (seen.size > 200) seen.clear();
  seen.set(computed, rgb);
  return rgb;
}
