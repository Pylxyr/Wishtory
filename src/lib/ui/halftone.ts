// A picture as Zenless prints it: rows of dots in its own colours. It can be drawn at any size and stays sharp, which a small
// picture that is stretched does not.

/** How many dots a printed picture is wide. */
export const ACROSS = 52;

/** One dot, in cells of the print: `x`, `y` and the radius `r`. */
export interface Dot { x: number; y: number; r: number; color: string }

/**
 * The dots of a picture that was sampled at `across` by `across`, four numbers for each pixel. As in every print the size of a dot
 * is what makes it strong: on a dark page it grows with the light of the picture, on a light one with its shadows.
 */
export function dotsOf(pixels: Uint8ClampedArray, across: number, dark: boolean): Dot[] {
  const dots: Dot[] = [];
  for (let i = 0; i < across * across; i++) {
    const [red, green, blue, alpha] = pixels.subarray(i * 4, i * 4 + 4), row = Math.floor(i / across);
    if (alpha < 64) continue;
    const light = (0.3 * red + 0.59 * green + 0.11 * blue) / 255;
    // On a dark page the shadows would be gone altogether, so they are lifted off it.
    const lift = dark ? Math.max(1, 120 / Math.max(red, green, blue, 40)) : 1;
    dots.push({
      x: (i % across) + 0.5 + (row % 2 ? 0.25 : -0.25), y: row + 0.5,
      r: (alpha / 255) * (0.16 + 0.42 * Math.sqrt(dark ? light : 1 - light)),
      color: `rgb(${[red, green, blue].map((v) => Math.min(255, Math.round(v * lift))).join(' ')})`
    });
  }
  return dots;
}

const known = new Map<string, Promise<Uint8ClampedArray | null>>();
/** The colours of a picture, one for every dot of its print; null when they cannot be read. Each is read once. */
export function sample(src: string): Promise<Uint8ClampedArray | null> {
  const found = known.get(src) ?? read(src, ACROSS);
  known.set(src, found);
  void found.then((pixels) => pixels ?? known.delete(src));
  return found;
}

async function read(src: string, across: number): Promise<Uint8ClampedArray | null> {
  const img = new Image();
  img.crossOrigin = 'anonymous';
  img.src = src;
  try {
    await img.decode();
    const canvas = Object.assign(document.createElement('canvas'), { width: across, height: across });
    const small = canvas.getContext('2d', { willReadFrequently: true });
    if (!small) return null;
    small.imageSmoothingQuality = 'high';
    small.drawImage(img, 0, 0, across, across);
    return small.getImageData(0, 0, across, across).data;
  } catch {
    return null;
  }
}
