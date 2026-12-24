// Prototype of the pity dial: one tick per pull. A tick's length is the chance of a five-star on that pull, so the
// soft-pity ramp is visible as the ticks grow; lit ticks are pulls spent; purple ones gave a four-star.
export function rate(i, soft, hard, base, step) { return i >= hard ? 1 : i < soft ? base : Math.min(1, base + step * (i - soft + 1)); }
export function drawDial(cv, { value, hard, soft, base = .006, step = .06, fours = [], style, css }) {
  const d = devicePixelRatio, w = cv.clientWidth, h = cv.clientHeight; cv.width = w * d; cv.height = h * d; const c = cv.getContext('2d'); c.scale(d, d); c.translate(w / 2, h / 2);
  const R = Math.min(w, h) / 2 - 4, IN = R * .80, MAX = R - IN; const gap = Math.PI * .30, a0 = Math.PI / 2 + gap / 2, span = Math.PI * 2 - gap;
  const S = { needle: { lw: 2.2, cap: 'round' }, bar: { lw: Math.max(3, (IN * span) / hard * .52), cap: 'butt' }, block: { lw: Math.max(4, (IN * span) / hard * .74), cap: 'butt' } }[style];
  c.lineWidth = S.lw; c.lineCap = S.cap;
  for (let i = 1; i <= hard; i++) { const a = a0 + ((i - .5) / hard) * span, r = rate(i, soft, hard, base, step); const len = MAX * (.20 + .80 * Math.pow(r, .62)); const lit = i <= value; const isSoft = i >= soft;
    c.strokeStyle = lit ? (fours.includes(i) ? css.purple : isSoft ? css.gold : css.accent) : isSoft ? css.goldDim : css.track; c.globalAlpha = lit ? 1 : .9;
    c.beginPath(); const skew = style === 'block' ? .02 : 0; c.moveTo(Math.cos(a) * IN, Math.sin(a) * IN); c.lineTo(Math.cos(a + skew) * (IN + len), Math.sin(a + skew) * (IN + len)); c.stroke(); }
  if (style !== 'block') { c.globalAlpha = .5; c.lineWidth = 1; c.strokeStyle = css.track; c.beginPath(); c.arc(0, 0, IN - 7, a0, a0 + span); c.stroke(); }
}
