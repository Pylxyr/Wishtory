<script lang="ts">
  // Tries each address in turn; when none loads (offline, or a name the host does not know yet) the
  // caller's fallback shows instead, so a missing picture never leaves a hole.
  //
  // `centre` is for transparent splash art, where the figure sits anywhere in the frame and the glow around it is
  // most of the picture: it finds where the ink really is and crops the view symmetrically around that, so the
  // figure lands in the middle of its tile instead of being cut by a fixed crop. It needs to read the pixels, which
  // the picture hosts allow; if one does not, the picture is shown whole.
  let { urls, alt = '', fallback = '', centre = false }: { urls: string[]; alt?: string; fallback?: string; centre?: boolean } = $props();
  let tried = $state(0);
  let loaded = $state(false);
  let view = $state('');
  $effect(() => { urls; tried = 0; loaded = false; view = ''; });

  function frame(img: HTMLImageElement) {
    if (!centre || !img.naturalWidth) return;
    try {
      const W = 96;
      const H = Math.max(8, Math.round((W * img.naturalHeight) / img.naturalWidth));
      const cv = document.createElement('canvas');
      cv.width = W; cv.height = H;
      const cx = cv.getContext('2d', { willReadFrequently: true });
      if (!cx) return;
      cx.drawImage(img, 0, 0, W, H);
      const px = cx.getImageData(0, 0, W, H).data;
      const col = new Array<number>(W).fill(0);
      const row = new Array<number>(H).fill(0);
      let sum = 0, sx = 0, sy = 0;
      for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
        if (px[(y * W + x) * 4 + 3] > 150) { col[x]++; row[y]++; sum++; sx += x; sy += y; }
      }
      if (sum < W * H * 0.04) return; // almost nothing opaque: show it whole
      // Sparks and stray pixels do not count: a column or row needs a few opaque pixels to be part of the picture.
      const first = (a: number[], min: number) => a.findIndex((n) => n >= min);
      const last = (a: number[], min: number) => a.length - 1 - [...a].reverse().findIndex((n) => n >= min);
      const x0 = first(col, 3), x1 = last(col, 3), y0 = first(row, 3), y1 = last(row, 3);
      if (x0 < 0 || y0 < 0 || x1 <= x0 || y1 <= y0) return;
      const mx = (sx / sum + 0.5) / W, my = (sy / sum + 0.5) / H; // the centre of mass of the ink, 0 to 1
      const l = x0 / W, r = (x1 + 1) / W, t = y0 / H, b = (y1 + 1) / H;
      // Symmetric about the centre of mass, as wide as the nearer edge of the ink allows.
      const hw = Math.min(mx - l, r - mx), hh = Math.min(my - t, b - my);
      if (hw < 0.2 || hh < 0.2) return; // the ink is lopsided; centring it would throw most of it away
      const pad = 0.02;
      const L = Math.max(0, mx - hw - pad), R = Math.min(1, mx + hw + pad), T = Math.max(0, my - hh - pad), B = Math.min(1, my + hh + pad);
      view = `inset(${(T * 100).toFixed(1)}% ${((1 - R) * 100).toFixed(1)}% ${((1 - B) * 100).toFixed(1)}% ${(L * 100).toFixed(1)}%)`;
    } catch { /* a host without cross-origin permission: the whole picture shows */ }
  }
</script>

{#if tried < urls.length}
  <img src={urls[tried]} {alt} loading="lazy" referrerpolicy="no-referrer" crossorigin={centre ? 'anonymous' : null}
    onload={(e) => { loaded = true; frame(e.currentTarget as HTMLImageElement); }} onerror={() => (tried += 1)}
    style:opacity={loaded ? 1 : 0} style:object-view-box={view || null} />
{/if}
{#if tried >= urls.length}<span class="fallback">{fallback}</span>{/if}
